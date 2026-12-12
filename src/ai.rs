use crate::config::Config;
use crate::fsutil::{self, Entry};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

const MAX_FILES: usize = 300;
const MAX_SNIPPETS: usize = 25;
const MAX_TOKENS: u32 = 8192;
const MAX_ANSWER_CHARS: usize = 40_000;
const RETRIES: u32 = 4;
const DEFAULT_SYSTEM: &str =
    "Tu es un assistant de classement de fichiers. Tu reponds uniquement en JSON valide, sans commentaire ni raisonnement.";

#[derive(Clone, Debug)]
pub struct PlanFile {
    pub from: PathBuf,
    pub name: String,
    pub to: PathBuf,
}

#[derive(Clone, Debug)]
pub struct PlanGroup {
    pub folder: String,
    pub files: Vec<PlanFile>,
    pub enabled: bool,
    pub existing: bool,
}

#[derive(Clone, Debug)]
pub struct SortPlan {
    pub folder: PathBuf,
    pub groups: Vec<PlanGroup>,
    pub notification: String,
    pub model: String,
    pub untouched: usize,
    pub total: usize,
}

impl SortPlan {
    pub fn enabled_moves(&self) -> usize {
        self.groups
            .iter()
            .filter(|g| g.enabled)
            .map(|g| g.files.len())
            .sum()
    }
}

pub enum AgentEvent {
    Progress(String),
    Plan(Result<SortPlan, String>),
    Test(Result<String, String>),
}

#[derive(Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Default, Debug)]
struct RawPlan {
    folders: Vec<String>,
    moves: Vec<RawMove>,
    notification: String,
}

#[derive(Debug)]
struct RawMove {
    file: String,
    folder: String,
}

fn build_prompt(folder: &Path, files: &[Entry], subdirs: &[String], cfg: &Config) -> String {
    let mut listing = Vec::new();
    let mut snippets = 0usize;
    for f in files {
        let mut obj = serde_json::json!({
            "n": f.name,
            "s": f.size,
            "m": fsutil::format_time(f.modified),
        });
        if !f.ext.is_empty() {
            obj["t"] = Value::String(f.ext.clone());
        }
        if cfg.include_snippets
            && snippets < MAX_SNIPPETS
            && fsutil::is_text_ext(&f.ext)
            && f.size < 256 * 1024
        {
            if let Some(s) = fsutil::snippet(&f.path, 240) {
                obj["extrait"] = Value::String(s);
                snippets += 1;
            }
        }
        listing.push(obj);
    }

    format!(
        r#"Tu es l'agent de tri de whyfiles, un explorateur de fichiers Windows.
Dossier analyse : {folder}
Nombre de fichiers a ranger : {count}
Sous-dossiers deja presents : {subdirs}

Fichiers a classer (JSON) :
{listing}

MISSION
Regroupe ces fichiers dans quelques dossiers thematiques clairs, avec des noms courts et parlants en francais (2 a 8 dossiers maximum). Appuie-toi sur le nom, l'extension, le type et, quand il est fourni, l'extrait de contenu. Tu peux reutiliser un sous-dossier existant s'il correspond vraiment. Laisse a la racine les fichiers vraiment inclassables : ne les mets pas dans "moves".
Noms de dossiers : pas de chemin, pas de "/" ni "\", pas de nom deja pris par un fichier. Un nom de 1 a 40 caracteres.

REPONSE
Ne reflechis pas a voix haute. N'ecris aucun raisonnement, aucune explication, aucune balise Markdown.
Reponds UNIQUEMENT avec un objet JSON valide, sans texte autour, au format exact :
{{"folders":["Nom dossier 1","Nom dossier 2"],"moves":[{{"file":"nom_exact_du_fichier.ext","folder":"Nom dossier 1"}}],"notification":"phrase en francais, a la premiere personne, qui annonce le resultat"}}
La notification doit etre concrete et chaleureuse, par exemple : "J'ai rangé 24 fichiers en 5 dossiers — Factures, Photos, Musique…". Maximum 180 caracteres, pas de retour a la ligne.
"file" doit reprendre exactement un nom de la liste. Chaque fichier apparait au plus une fois. "folder" ne contient que le nom du dossier, jamais un chemin."#,
        folder = folder.display(),
        count = files.len(),
        subdirs = if subdirs.is_empty() {
            "(aucun)".to_string()
        } else {
            subdirs.join(", ")
        },
        listing = serde_json::to_string(&listing).unwrap_or_else(|_| "[]".into()),
    )
}

struct ApiFailure {
    code: Option<u16>,
    message: String,
}

fn no_think_model(_model: &str) -> bool {
    // Les modeles servis par NVIDIA NIM comprennent ce drapeau vLLM : on coupe
    // le raisonnement, ce qui rend le tri beaucoup plus rapide et evite que le
    // budget de tokens soit mange avant le JSON. Si un modele le refuse, on
    // reessaie automatiquement sans le drapeau (voir `chat`).
    true
}

fn chat(cfg: &Config, prompt: &str, max_tokens: u32) -> Result<String, String> {
    chat_with_system(cfg, DEFAULT_SYSTEM, prompt, max_tokens)
}

/// Appel générique au modèle, utilisé par WhyCode et par le tri.
pub fn complete(
    cfg: &Config,
    system: &str,
    prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    chat_with_system(cfg, system, prompt, max_tokens)
}

/// Fragment reçu en streaming : raisonnement ou contenu de la réponse.
#[derive(Clone, Debug)]
pub enum StreamPart {
    Reasoning(String),
    Content(String),
}

/// Appel en streaming (SSE), utilisé par WhyCode pour afficher la réflexion et
/// la réponse au fil de l'eau. Retourne le contenu complet.
pub fn complete_stream<F>(
    cfg: &Config,
    system: &str,
    prompt: &str,
    max_tokens: u32,
    enable_thinking: bool,
    mut on_part: F,
) -> Result<String, String>
where
    F: FnMut(StreamPart),
{
    if cfg.api_key.trim().is_empty() {
        return Err("Aucune clé API NVIDIA configurée. Ouvre Paramètres → Agent IA.".into());
    }
    let url = if cfg.base_url.trim().is_empty() {
        crate::config::DEFAULT_URL
    } else {
        cfg.base_url.trim()
    };
    let body = serde_json::json!({
        "model": cfg.model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt}
        ],
        "temperature": 0.2,
        "top_p": 0.9,
        "max_tokens": max_tokens.clamp(512, 16384),
        "stream": true,
        "chat_template_kwargs": { "enable_thinking": enable_thinking }
    });

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(180))
        .timeout_write(Duration::from_secs(30))
        .build();

    let mut last_error = String::new();
    for attempt in 0..3 {
        let resp = match agent
            .post(url)
            .set("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
            .set("Content-Type", "application/json")
            .set("Accept", "text/event-stream")
            .send_json(body.clone())
        {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let text = r.into_string().unwrap_or_default();
                last_error = format!(
                    "Erreur API {code} : {}",
                    text.chars().take(240).collect::<String>()
                );
                if retryable(Some(code)) && attempt < 2 {
                    std::thread::sleep(Duration::from_millis(1500 * (1u64 << attempt)));
                    continue;
                }
                // Certains modèles refusent le streaming ou le drapeau de
                // raisonnement : on retombe sur un appel classique.
                return chat_with_system(cfg, system, prompt, max_tokens);
            }
            Err(e) => {
                last_error = format!("Connexion impossible : {e}");
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(1500 * (1u64 << attempt)));
                    continue;
                }
                return Err(last_error);
            }
        };

        let mut content = String::new();
        let reader = BufReader::new(resp.into_reader());
        for line in reader.lines() {
            let Ok(line) = line else { break };
            let Some(data) = line.strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data.is_empty() {
                continue;
            }
            if data == "[DONE]" {
                break;
            }
            let Ok(value) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            let Some(delta) = value
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("delta"))
            else {
                continue;
            };
            if let Some(reasoning) = delta.get("reasoning_content").and_then(|v| v.as_str()) {
                if !reasoning.is_empty() {
                    on_part(StreamPart::Reasoning(reasoning.to_string()));
                }
            }
            if let Some(part) = delta.get("content").and_then(|v| v.as_str()) {
                if !part.is_empty() {
                    content.push_str(part);
                    on_part(StreamPart::Content(part.to_string()));
                }
            }
        }

        if !content.trim().is_empty() {
            return Ok(content);
        }
        last_error = "Le modèle n'a renvoyé aucun contenu en streaming.".into();
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(800));
        }
    }
    // Dernier recours : appel non-streaming.
    chat_with_system(cfg, system, prompt, max_tokens).map_err(|e| {
        if e.is_empty() {
            last_error
        } else {
            e
        }
    })
}

fn chat_with_system(
    cfg: &Config,
    system: &str,
    prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    if cfg.api_key.trim().is_empty() {
        return Err("Aucune clé API NVIDIA configurée. Ouvre Paramètres → Agent IA.".into());
    }
    let mut tokens = max_tokens.clamp(256, 16384);
    let mut disable_thinking = no_think_model(&cfg.model);
    let mut last_error = String::new();

    for attempt in 0..RETRIES {
        match chat_once(cfg, system, prompt, tokens, disable_thinking) {
            Ok(text) if !text.trim().is_empty() => return Ok(text),
            Ok(_) => {
                last_error = "Le modèle a renvoyé une réponse vide (budget de tokens épuisé).".into();
                tokens = (tokens * 2).min(16384);
            }
            Err(failure) => {
                last_error = failure.message;
                // Certains modèles refusent chat_template_kwargs : on réessaie
                // sans couper le raisonnement.
                if failure.code == Some(400) && disable_thinking {
                    disable_thinking = false;
                    continue;
                }
                if failure.code == Some(400)
                    && last_error.to_lowercase().contains("max_tokens")
                    && tokens > 1024
                {
                    tokens /= 2;
                    continue;
                }
                if !retryable(failure.code) {
                    return Err(last_error);
                }
            }
        }
        if attempt + 1 < RETRIES {
            std::thread::sleep(Duration::from_millis(1500 * (1u64 << attempt)));
        }
    }
    Err(last_error)
}

fn retryable(code: Option<u16>) -> bool {
    matches!(
        code,
        None | Some(408) | Some(425) | Some(429) | Some(500) | Some(502) | Some(503) | Some(504)
    )
}

fn chat_once(
    cfg: &Config,
    system: &str,
    prompt: &str,
    max_tokens: u32,
    disable_thinking: bool,
) -> Result<String, ApiFailure> {
    let url = if cfg.base_url.trim().is_empty() {
        crate::config::DEFAULT_URL
    } else {
        cfg.base_url.trim()
    };
    let mut body = serde_json::json!({
        "model": cfg.model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": prompt}
        ],
        "temperature": 0.2,
        "top_p": 0.9,
        "max_tokens": max_tokens,
        "stream": false
    });
    if disable_thinking {
        body["chat_template_kwargs"] = serde_json::json!({ "enable_thinking": false });
    }

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(240))
        .build();
    let resp = agent
        .post(url)
        .set("Authorization", &format!("Bearer {}", cfg.api_key.trim()))
        .set("Accept", "application/json")
        .set("Content-Type", "application/json")
        .send_string(&body.to_string());

    let text = match resp {
        Ok(r) => r
            .into_string()
            .map_err(|e| ApiFailure {
                code: None,
                message: format!("Lecture de la réponse impossible : {e}"),
            })?,
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            return Err(ApiFailure {
                code: Some(code),
                message: api_error_message(code, &body),
            });
        }
        Err(ureq::Error::Transport(t)) => {
            return Err(ApiFailure {
                code: None,
                message: format!(
                    "Connexion impossible à NVIDIA : {t}\nVérifie ta connexion internet et l'URL de l'API."
                ),
            })
        }
    };

    let v: Value = serde_json::from_str(&text).map_err(|_| ApiFailure {
        code: Some(200),
        message: format!(
            "Réponse illisible de l'API : {}",
            text.chars().take(300).collect::<String>()
        ),
    })?;
    if let Some(err) = v.get("detail").and_then(|d| d.as_str()) {
        return Err(ApiFailure {
            code: Some(200),
            message: format!("Erreur API : {err}"),
        });
    }
    let choice = v.get("choices").and_then(|c| c.get(0));
    let message = choice.and_then(|c| c.get("message"));
    let mut content = message.map(message_text).unwrap_or_default();
    if content.trim().is_empty() {
        if let Some(reasoning) = message
            .and_then(|m| m.get("reasoning_content").or_else(|| m.get("reasoning")))
            .and_then(|r| r.as_str())
        {
            content = reasoning.to_string();
        }
    }
    if content.trim().is_empty() {
        let reason = choice
            .and_then(|c| c.get("finish_reason"))
            .and_then(|r| r.as_str())
            .unwrap_or("inconnue");
        return Err(ApiFailure {
            code: None,
            message: format!(
                "Le modèle n'a produit aucun texte (fin : {reason}). Essaie un autre modèle dans les paramètres."
            ),
        });
    }
    if content.chars().count() > MAX_ANSWER_CHARS {
        content = content.chars().take(MAX_ANSWER_CHARS).collect();
    }
    Ok(content)
}

fn message_text(m: &Value) -> String {
    if let Some(s) = m.get("content").and_then(|c| c.as_str()) {
        return s.to_string();
    }
    if let Some(parts) = m.get("content").and_then(|c| c.as_array()) {
        let mut out = String::new();
        for p in parts {
            if let Some(t) = p.get("text").and_then(|t| t.as_str()) {
                out.push_str(t);
            }
        }
        return out;
    }
    String::new()
}

fn api_error_message(code: u16, body: &str) -> String {
    let hint = match code {
        400 => "Requête refusée par NVIDIA (paramètres du modèle).",
        401 => "Clé API refusée. Vérifie ta clé sur build.nvidia.com.",
        402 => "Crédit ou quota insuffisant sur ton compte NVIDIA.",
        403 => "Accès refusé à ce modèle avec cette clé.",
        404 => "Modèle obsolète ou indisponible. Choisis « Nemotron 3.5 Super VL » dans les paramètres.",
        429 => "Trop de requêtes (limite de débit NVIDIA). Réessaie dans un instant.",
        500 | 502 | 503 | 504 => "Les serveurs NVIDIA sont surchargés. Nouvelle tentative…",
        _ => "L'API NVIDIA a renvoyé une erreur.",
    };
    let detail = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("detail")
                .and_then(|d| d.as_str())
                .or_else(|| v.get("error").and_then(|e| e.get("message")).and_then(|d| d.as_str()))
                .or_else(|| v.get("message").and_then(|d| d.as_str()))
                .or_else(|| v.get("title").and_then(|d| d.as_str()))
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| body.chars().take(300).collect());
    if detail.is_empty() {
        format!("{hint}\nHTTP {code}")
    } else {
        format!("{hint}\nHTTP {code} — {detail}")
    }
}

// ---------------------------------------------------------------------------
// Lecture tolerante du plan renvoye par le modele
// ---------------------------------------------------------------------------

fn parse_plan(raw: &str, known: &HashSet<String>) -> Option<RawPlan> {
    let mut plan = match extract_json(raw) {
        Some(v) => normalize_plan(&v, known),
        None => RawPlan::default(),
    };
    if plan.moves.is_empty() {
        scan_moves(raw, known, &mut plan);
    }
    if plan.moves.is_empty() && plan.folders.is_empty() {
        return None;
    }
    Some(plan)
}

fn extract_json(raw: &str) -> Option<Value> {
    let text = raw.trim().trim_start_matches('\u{feff}');
    let start = text.find('{')?;
    let slice = &text[start..];
    if let Ok(v) = serde_json::from_str::<Value>(slice) {
        return Some(v);
    }
    // Tolere le texte avant/apres la premiere valeur JSON.
    if let Some(Ok(v)) = serde_json::Deserializer::from_str(slice)
        .into_iter::<Value>()
        .next()
    {
        return Some(v);
    }
    if let Some(end) = slice.rfind('}') {
        if let Ok(v) = serde_json::from_str::<Value>(&slice[..=end]) {
            return Some(v);
        }
    }
    // Repare un JSON tronque (budget de tokens atteint).
    let repaired = repair_json(slice);
    serde_json::from_str::<Value>(&repaired).ok()
}

fn repair_json(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() + 24);
    let mut stack: Vec<char> = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else {
            match c {
                '"' => {
                    in_string = true;
                    out.push(c);
                }
                '{' => {
                    stack.push('}');
                    out.push(c);
                }
                '[' => {
                    stack.push(']');
                    out.push(c);
                }
                '}' | ']' => {
                    drop_trailing_comma(&mut out);
                    if stack.last() == Some(&c) {
                        stack.pop();
                    }
                    out.push(c);
                }
                ',' => {
                    let next = chars[i + 1..].iter().find(|ch| !ch.is_whitespace()).copied();
                    if !matches!(next, Some('}') | Some(']')) {
                        out.push(c);
                    }
                }
                _ => out.push(c),
            }
        }
        i += 1;
    }
    if in_string {
        out.push('"');
    }
    while let Some(c) = stack.pop() {
        out.push(c);
    }
    out
}

fn drop_trailing_comma(out: &mut String) {
    while out.chars().last().map(|c| c.is_whitespace()).unwrap_or(false) {
        out.pop();
    }
    if out.ends_with(',') {
        out.pop();
    }
}

fn normalize_plan(root: &Value, known: &HashSet<String>) -> RawPlan {
    let mut plan = RawPlan::default();
    let obj = locate_plan(root).unwrap_or(root);

    if let Some(notification) = find_string(
        obj,
        &["notification", "notify", "resume", "summary", "message"],
        0,
    ) {
        plan.notification = notification;
    }

    if let Some(folders) = find_key(obj, &["folders", "dossiers", "categories", "groupes"], 0) {
        collect_folders(folders, known, &mut plan);
    }
    if let Some(moves) = find_key(
        obj,
        &["moves", "deplacements", "placements", "assignments", "files"],
        0,
    ) {
        collect_moves(moves, known, &mut plan);
    }
    plan
}

fn locate_plan(v: &Value) -> Option<&Value> {
    if let Value::Object(map) = v {
        if map.contains_key("moves")
            || map.contains_key("folders")
            || map.contains_key("deplacements")
            || map.contains_key("dossiers")
        {
            return Some(v);
        }
        for key in ["plan", "result", "resultat", "data", "output", "response"] {
            if let Some(child) = map.get(key) {
                if let Some(found) = locate_plan(child) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn find_key<'a>(v: &'a Value, keys: &[&str], depth: usize) -> Option<&'a Value> {
    if depth > 4 {
        return None;
    }
    if let Value::Object(map) = v {
        for k in keys {
            if let Some(x) = map.get(*k) {
                return Some(x);
            }
        }
        for child in map.values() {
            if child.is_object() {
                if let Some(found) = find_key(child, keys, depth + 1) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn find_string(v: &Value, keys: &[&str], depth: usize) -> Option<String> {
    if depth > 4 {
        return None;
    }
    if let Value::Object(map) = v {
        for k in keys {
            if let Some(s) = map.get(*k).and_then(|x| x.as_str()) {
                if !s.trim().is_empty() {
                    return Some(s.to_string());
                }
            }
        }
        for child in map.values() {
            if child.is_object() {
                if let Some(found) = find_string(child, keys, depth + 1) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn collect_folders(v: &Value, known: &HashSet<String>, plan: &mut RawPlan) {
    match v {
        Value::Array(items) => {
            for item in items {
                match item {
                    Value::String(s) => push_folder_name(s, plan),
                    Value::Object(map) => {
                        let name = map
                            .get("name")
                            .or_else(|| map.get("folder"))
                            .and_then(|x| x.as_str());
                        if let Some(name) = name {
                            push_folder_name(name, plan);
                        }
                        for key in ["files", "fichiers"] {
                            if let (Some(folder), Some(Value::Array(files))) = (name, map.get(key)) {
                                for f in files {
                                    if let Some(file) = f.as_str() {
                                        push_move(plan, file, folder, known);
                                    }
                                }
                            }
                        }
                    }
                    Value::Array(pair) if pair.len() >= 2 => {
                        if let (Some(file), Some(folder)) = (pair[0].as_str(), pair[1].as_str()) {
                            push_move(plan, file, folder, known);
                        }
                    }
                    _ => {}
                }
            }
        }
        Value::Object(map) => {
            for (key, value) in map {
                let key_is_file = known.contains(&clean_file(key).to_lowercase());
                match value {
                    Value::String(s) => {
                        if key_is_file {
                            push_move(plan, key, s, known);
                        } else {
                            push_folder_name(key, plan);
                        }
                    }
                    Value::Array(items) => {
                        let folder = clean_folder(key);
                        for item in items {
                            match item {
                                Value::String(file) => push_move(plan, file, &folder, known),
                                Value::Object(o) => {
                                    if let Some(file) = o
                                        .get("file")
                                        .or_else(|| o.get("name"))
                                        .and_then(|x| x.as_str())
                                    {
                                        push_move(plan, file, &folder, known);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    Value::Object(_) => {
                        if key_is_file {
                            if let Some(folder) = value
                                .get("folder")
                                .or_else(|| value.get("name"))
                                .and_then(|x| x.as_str())
                            {
                                push_move(plan, key, folder, known);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Value::String(s) => push_folder_name(s, plan),
        _ => {}
    }
}

fn collect_moves(v: &Value, known: &HashSet<String>, plan: &mut RawPlan) {
    match v {
        Value::Array(items) => {
            for item in items {
                collect_move_item(item, known, plan);
            }
        }
        Value::Object(map) => {
            if has_move_shape(v) {
                collect_move_item(v, known, plan);
            } else {
                for (file, folder) in map {
                    let file = clean_file(file);
                    if !known.contains(&file.to_lowercase()) {
                        continue;
                    }
                    if let Some(folder) = folder.as_str() {
                        push_move(plan, &file, folder, known);
                    } else if let Some(first) = folder
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|x| x.as_str())
                    {
                        push_move(plan, &file, first, known);
                    }
                }
            }
        }
        Value::String(s) => {
            if let Some((file, folder)) = split_arrow(s) {
                push_move(plan, file, folder, known);
            }
        }
        _ => {}
    }
}

fn collect_move_item(item: &Value, known: &HashSet<String>, plan: &mut RawPlan) {
    match item {
        Value::Object(map) => {
            let file = map
                .get("file")
                .or_else(|| map.get("source"))
                .or_else(|| map.get("from"))
                .or_else(|| map.get("fichier"))
                .or_else(|| map.get("name"))
                .and_then(|x| x.as_str());
            let folder = map
                .get("folder")
                .or_else(|| map.get("destination"))
                .or_else(|| map.get("to"))
                .or_else(|| map.get("category"))
                .or_else(|| map.get("dir"))
                .or_else(|| map.get("dossier"))
                .and_then(|x| x.as_str());
            if let (Some(file), Some(folder)) = (file, folder) {
                push_move(plan, file, folder, known);
            } else if let Some(folder) = map.get("folder").and_then(|x| x.as_str()) {
                if let Some(files) = map.get("files").and_then(|x| x.as_array()) {
                    for f in files {
                        if let Some(name) = f.as_str() {
                            push_move(plan, name, folder, known);
                        }
                    }
                }
            }
        }
        Value::Array(pair) if pair.len() >= 2 => {
            if let (Some(file), Some(folder)) = (pair[0].as_str(), pair[1].as_str()) {
                push_move(plan, file, folder, known);
            }
        }
        Value::String(s) => {
            if let Some((file, folder)) = split_arrow(s) {
                push_move(plan, file, folder, known);
            }
        }
        _ => {}
    }
}

fn has_move_shape(v: &Value) -> bool {
    if let Value::Object(map) = v {
        let file = map.contains_key("file")
            || map.contains_key("source")
            || map.contains_key("from")
            || map.contains_key("fichier");
        let folder = map.contains_key("folder")
            || map.contains_key("destination")
            || map.contains_key("to")
            || map.contains_key("category");
        return file && folder;
    }
    false
}

fn push_folder_name(name: &str, plan: &mut RawPlan) {
    let name = clean_folder(name);
    if !name.is_empty() && !plan.folders.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
        plan.folders.push(name);
    }
}

fn push_move(plan: &mut RawPlan, file: &str, folder: &str, known: &HashSet<String>) {
    let file = clean_file(file);
    if file.is_empty() || !known.contains(&file.to_lowercase()) {
        return;
    }
    let folder = folder_from_destination(folder, &file);
    if folder.is_empty() {
        return;
    }
    plan.moves.push(RawMove { file, folder });
}

fn clean_file(raw: &str) -> String {
    let cleaned = trim_wrappers(raw).replace('\\', "/");
    let last = cleaned
        .rsplit('/')
        .find(|p| !p.is_empty() && *p != "." && *p != "..")
        .unwrap_or(&cleaned);
    trim_wrappers(last).to_string()
}

fn clean_folder(raw: &str) -> String {
    let name = fsutil::sanitize_folder_name(&clean_file(raw));
    if name.eq_ignore_ascii_case("racine")
        || name.eq_ignore_ascii_case("root")
        || name.eq_ignore_ascii_case("aucun")
    {
        String::new()
    } else {
        name
    }
}

fn folder_from_destination(dest: &str, file: &str) -> String {
    let cleaned = trim_wrappers(dest).replace('\\', "/");
    let parts: Vec<&str> = cleaned
        .split('/')
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let candidate = if parts.len() >= 2 {
        let last = parts[parts.len() - 1];
        if last.eq_ignore_ascii_case(file) || (last.contains('.') && !last.contains(' ')) {
            parts[parts.len() - 2]
        } else {
            last
        }
    } else {
        parts[0]
    };
    // Evite de creer un dossier "C:" a partir d'un chemin absolu mal lu.
    if candidate.len() <= 2 && candidate.ends_with(':') {
        return String::new();
    }
    clean_folder(candidate)
}

fn trim_wrappers(raw: &str) -> &str {
    raw.trim().trim_matches(|c| {
        matches!(c, '"' | '\'' | '`' | '*' | '\u{feff}' | '\u{00a0}')
    })
    .trim()
}

fn split_arrow(line: &str) -> Option<(&str, &str)> {
    for sep in ["->", "=>", "→", "⟶"] {
        if let Some(i) = line.find(sep) {
            let file = line[..i].trim();
            let folder = line[i + sep.len()..].trim();
            if !file.is_empty() && !folder.is_empty() {
                return Some((file, folder));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Filet de securite : extraction directe des paires fichier/dossier dans une
// reponse tronquee, en Markdown ou dans un schema inattendu.
// ---------------------------------------------------------------------------

fn scan_moves(raw: &str, known: &HashSet<String>, plan: &mut RawPlan) {
    for key in ["\"file\"", "\"source\"", "\"from\"", "\"fichier\""] {
        let mut from = 0usize;
        while let Some(rel) = raw[from..].find(key) {
            let pos = from + rel;
            if let Some((file, end)) = json_string_after(raw, pos + key.len()) {
                if let Some((folder, _)) = find_next_folder(raw, end) {
                    push_move(plan, &file, &folder, known);
                }
            }
            from = pos + key.len();
        }
    }
    for line in raw.lines() {
        let line = line.trim().trim_start_matches(|c: char| {
            c == '-' || c == '*' || c == '•' || c.is_whitespace()
        });
        if let Some((file, folder)) = split_arrow(line) {
            push_move(plan, file, folder, known);
        }
    }
}

fn json_string_after(s: &str, start: usize) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut i = start;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    let begin = i;
    i += 1;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
        } else if b == b'\\' {
            escaped = true;
        } else if b == b'"' {
            break;
        }
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    let literal = &s[begin..=i];
    let value = serde_json::from_str::<String>(literal).ok()?;
    Some((value, i + 1))
}

fn find_next_folder(s: &str, from: usize) -> Option<(String, usize)> {
    let keys = [
        "\"folder\"",
        "\"destination\"",
        "\"to\"",
        "\"category\"",
        "\"dossier\"",
    ];
    let mut best: Option<(usize, &str)> = None;
    for key in keys {
        if let Some(rel) = s[from..].find(key) {
            let pos = from + rel;
            if best.map(|(p, _)| pos < p).unwrap_or(true) {
                best = Some((pos, key));
            }
        }
    }
    let (pos, key) = best?;
    json_string_after(s, pos + key.len())
}

// ---------------------------------------------------------------------------
// Tri
// ---------------------------------------------------------------------------

fn fallback_notification(moved: usize, folders: &[String]) -> String {
    if moved == 0 {
        "J'ai analysé le dossier, mais je n'ai rien trouvé à déplacer.".to_string()
    } else if folders.is_empty() {
        format!("J'ai rangé {moved} fichiers.")
    } else {
        let shown: Vec<&str> = folders.iter().take(3).map(|s| s.as_str()).collect();
        let more = if folders.len() > 3 { "…" } else { "" };
        format!(
            "J'ai rangé {moved} fichiers en {} dossiers : {}{}.",
            folders.len(),
            shown.join(", "),
            more
        )
    }
}

fn sort_folder(folder: &Path, cfg: &Config) -> Result<SortPlan, String> {
    let entries = fsutil::read_dir(folder, false)
        .map_err(|e| format!("Impossible de lire le dossier : {e}"))?;
    let all_names: HashSet<String> = entries.iter().map(|e| e.name.to_lowercase()).collect();
    let mut files: Vec<Entry> = entries.into_iter().filter(|e| !e.is_dir).collect();
    files.sort_by_key(|f| f.name.to_lowercase());
    let total = files.len();
    if total == 0 {
        return Err("Ce dossier ne contient aucun fichier à trier.".into());
    }
    if files.len() > MAX_FILES {
        files.truncate(MAX_FILES);
    }

    let mut subdirs: Vec<String> = std::fs::read_dir(folder)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| !n.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    subdirs.sort();
    subdirs.truncate(40);

    let prompt = build_prompt(folder, &files, &subdirs, cfg);
    let max_tokens = (1800 + files.len() as u32 * 40).clamp(2048, MAX_TOKENS);
    let known: HashSet<String> = files.iter().map(|f| f.name.to_lowercase()).collect();

    let mut answer = chat(cfg, &prompt, max_tokens)?;
    let mut parsed = parse_plan(&answer, &known);

    if parsed
        .as_ref()
        .map(|p| p.moves.is_empty())
        .unwrap_or(true)
    {
        // Une seule seconde chance, avec une consigne plus stricte : cela
        // rattrape les reponses coupees ou les modeles bavards.
        let retry_prompt = format!(
            "{prompt}\n\nIMPORTANT : la reponse precedente n'etait pas exploitable. \
             Renvoie UNIQUEMENT l'objet JSON complet, sans raisonnement ni texte autour. \
             Utilise exactement les cles \"folders\", \"moves\" et \"notification\"."
        );
        let retry_tokens = (max_tokens * 2).min(16384);
        if let Ok(second) = chat(cfg, &retry_prompt, retry_tokens) {
            if let Some(plan) = parse_plan(&second, &known) {
                if !plan.moves.is_empty() {
                    answer = second;
                    parsed = Some(plan);
                }
            }
        }
    }

    let raw = parsed.ok_or_else(|| {
        format!(
            "L'IA n'a pas renvoyé un JSON exploitable. Réponse reçue :\n{}",
            answer.chars().take(500).collect::<String>()
        )
    })?;
    if raw.moves.is_empty() {
        return Err(format!(
            "L'IA n'a proposé aucun rangement exploitable.\nRéponse reçue :\n{}",
            answer.chars().take(400).collect::<String>()
        ));
    }

    let by_name: HashMap<String, &Entry> = files
        .iter()
        .map(|f| (f.name.to_lowercase(), f))
        .collect();
    let mut by_stem: HashMap<String, Vec<&Entry>> = HashMap::new();
    for f in &files {
        if let Some(stem) = Path::new(&f.name).file_stem() {
            by_stem
                .entry(stem.to_string_lossy().to_lowercase())
                .or_default()
                .push(f);
        }
    }
    let existing_dirs: HashSet<String> = subdirs.iter().map(|d| d.to_lowercase()).collect();

    let mut groups: Vec<PlanGroup> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut touched = 0usize;

    for mv in raw.moves {
        let key = mv.file.to_lowercase();
        if !seen.insert(key.clone()) {
            continue;
        }
        let Some(entry) = lookup_entry(&by_name, &by_stem, &mv.file) else {
            continue;
        };
        let mut folder_name = fsutil::sanitize_folder_name(&mv.folder);
        if folder_name.is_empty() {
            continue;
        }
        // Un dossier ne peut pas porter le nom d'un fichier deja present.
        if all_names.contains(&folder_name.to_lowercase()) {
            folder_name.push_str(" (dossier)");
        }
        touched += 1;
        let target_dir = folder.join(&folder_name);
        let target = target_dir.join(&entry.name);
        if let Some(g) = groups
            .iter_mut()
            .find(|g| g.folder.eq_ignore_ascii_case(&folder_name))
        {
            g.files.push(PlanFile {
                from: entry.path.clone(),
                name: entry.name.clone(),
                to: target,
            });
        } else {
            groups.push(PlanGroup {
                existing: existing_dirs.contains(&folder_name.to_lowercase()),
                folder: folder_name,
                files: vec![PlanFile {
                    from: entry.path.clone(),
                    name: entry.name.clone(),
                    to: target,
                }],
                enabled: true,
            });
        }
    }

    // Un dossier annonce mais vide ne sert a rien.
    for f in raw.folders {
        let name = fsutil::sanitize_folder_name(&f);
        if name.is_empty() {
            continue;
        }
        if !groups.iter().any(|g| g.folder.eq_ignore_ascii_case(&name)) {
            groups.push(PlanGroup {
                existing: existing_dirs.contains(&name.to_lowercase()),
                folder: name,
                files: Vec::new(),
                enabled: false,
            });
        }
    }
    groups.retain(|g| !g.files.is_empty());
    groups.sort_by(|a, b| b.files.len().cmp(&a.files.len()));

    if groups.is_empty() || touched == 0 {
        return Err("L'IA n'a proposé aucun rangement exploitable pour ces fichiers.".into());
    }

    let mut notification = raw
        .notification
        .replace('\n', " ")
        .replace('\r', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if notification.chars().count() > 220 {
        notification = notification.chars().take(217).collect::<String>() + "…";
    }
    if notification.trim().is_empty() {
        let names: Vec<String> = groups.iter().map(|g| g.folder.clone()).collect();
        notification = fallback_notification(touched, &names);
    }

    Ok(SortPlan {
        folder: folder.to_path_buf(),
        groups,
        notification,
        model: cfg.model.clone(),
        untouched: total.saturating_sub(touched),
        total,
    })
}

fn lookup_entry<'a>(
    by_name: &HashMap<String, &'a Entry>,
    by_stem: &HashMap<String, Vec<&'a Entry>>,
    name: &str,
) -> Option<&'a Entry> {
    let cleaned = clean_file(name);
    let key = cleaned.to_lowercase();
    if let Some(e) = by_name.get(&key) {
        return Some(*e);
    }
    // Le modele omet parfois l'extension : on accepte une racine unique.
    let stem = Path::new(&cleaned)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())?;
    match by_stem.get(&stem) {
        Some(list) if list.len() == 1 => list.first().copied(),
        _ => None,
    }
}

pub fn spawn_sort(folder: PathBuf, cfg: Config, tx: Sender<AgentEvent>) {
    std::thread::spawn(move || {
        let _ = tx.send(AgentEvent::Progress("Lecture du dossier…".into()));
        let _ = tx.send(AgentEvent::Progress(format!(
            "Analyse par {}…",
            cfg.model_label()
        )));
        let res = sort_folder(&folder, &cfg);
        let _ = tx.send(AgentEvent::Plan(res));
    });
}

pub fn spawn_test(cfg: Config, tx: Sender<AgentEvent>) {
    std::thread::spawn(move || {
        // Un test court mais realiste : il verifie le modele, la cle et la
        // capacite a produire du JSON, sans consommer beaucoup de tokens.
        let prompt = "Reponds uniquement avec cet objet JSON, sans explication : {\"ok\":true}";
        let res = chat(&cfg, prompt, 256).map(|s| {
            let clean = s
                .replace('\n', " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            clean.chars().take(160).collect::<String>()
        });
        let _ = tx.send(AgentEvent::Test(res));
    });
}

/// Ecrit une icone .ico simple (bleue, avec un fichier blanc) dans le dossier de donnees.
/// Utilisee pour la notification et le raccourci du menu Demarrer.
pub fn write_app_icon() {
    let path = crate::config::data_dir().join("whyfiles.ico");
    if path.exists() {
        return;
    }
    let ico = crate::icon::ico_bytes();
    let _ = std::fs::write(path, ico);
}

// ---------------------------------------------------------------------------
// Tests du parseur (sans reseau)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> HashSet<String> {
        ["facture_edf.pdf", "photo.jpg", "contrat.docx"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    fn check(raw: &str) -> RawPlan {
        parse_plan(raw, &known()).expect("plan")
    }

    #[test]
    fn standard_plan() {
        let p = check(
            r#"{"folders":["Factures"],"moves":[{"file":"facture_edf.pdf","folder":"Factures"}],"notification":"ok"}"#,
        );
        assert_eq!(p.moves.len(), 1);
        assert_eq!(p.moves[0].folder, "Factures");
    }

    #[test]
    fn fenced_with_text() {
        let p = check(
            "Voici le plan :\n```json\n{\"folders\":[],\"moves\":[{\"file\":\"photo.jpg\",\"folder\":\"Photos\"}],\"notification\":\"ok\"}\n```\nBonne journée",
        );
        assert_eq!(p.moves.len(), 1);
        assert_eq!(p.moves[0].folder, "Photos");
    }

    #[test]
    fn source_destination() {
        let p = check(
            r#"{"moves":[{"source":"contrat.docx","destination":"Travail/contrats/contrat.docx"}]}"#,
        );
        assert_eq!(p.moves.len(), 1);
        assert_eq!(p.moves[0].folder, "contrats");
    }

    #[test]
    fn arrow_strings() {
        let p = check(r#"{"moves":["photo.jpg -> Photos","contrat.docx => Travail"]}"#);
        assert_eq!(p.moves.len(), 2);
    }

    #[test]
    fn folders_map() {
        let p = check(r#"{"folders":{"facture_edf.pdf":"Factures","photo.jpg":"Photos"}}"#);
        assert_eq!(p.moves.len(), 2);
    }

    #[test]
    fn categories_map() {
        let p = check(r#"{"folders":{"Factures":["facture_edf.pdf"],"Photos":["photo.jpg"]}}"#);
        assert_eq!(p.moves.len(), 2);
        assert!(p.moves.iter().any(|m| m.folder == "Factures"));
    }

    #[test]
    fn truncated_json() {
        let p = check(
            r#"{"folders":["Factures"],"moves":[{"file":"facture_edf.pdf","folder":"Factures"},{"file":"photo.jpg","folder":"Photos""#,
        );
        assert!(!p.moves.is_empty());
    }

    /// Verifie la config sauvegardee (cle + modele) et le test de connexion
    /// utilise par le bouton des parametres.
    #[test]
    #[ignore]
    fn live_connection_from_saved_config() {
        let cfg = Config::load();
        assert!(!cfg.api_key.trim().is_empty(), "aucune clé dans la config");
        assert_eq!(cfg.model, crate::config::DEFAULT_MODEL);
        let (tx, rx) = std::sync::mpsc::channel();
        spawn_test(cfg, tx);
        match rx.recv_timeout(std::time::Duration::from_secs(120)) {
            Ok(AgentEvent::Test(Ok(msg))) => eprintln!("OK — {msg}"),
            Ok(AgentEvent::Test(Err(err))) => panic!("test IA en echec : {err}"),
            _ => panic!("aucune reponse du test"),
        }
    }
    /// Test reel contre l'API NVIDIA avec le dossier de demonstration.
    ///   $env:NVIDIA_API_KEY="nvapi-…"; cargo test --release live_sort_demo -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_sort_demo() {
        let key = std::env::var("NVIDIA_API_KEY").expect("NVIDIA_API_KEY manquante");
        let folder = std::env::var("WHYFILES_TEST_DIR").unwrap_or_else(|_| {
            let home = std::env::var("USERPROFILE").unwrap_or_default();
            format!(r"{home}\Documents\whyfiles-demo")
        });
        assert!(
            Path::new(&folder).is_dir(),
            "dossier de test introuvable : {folder}"
        );
        let mut cfg = Config::default();
        cfg.api_key = key;
        if let Ok(model) = std::env::var("WHYFILES_TEST_MODEL") {
            cfg.model = model;
        }
        let started = std::time::Instant::now();
        let plan = sort_folder(Path::new(&folder), &cfg).expect("tri IA");
        eprintln!(
            "OK en {:.1}s — {} fichiers, {} groupes, {} déplacements, modèle {}",
            started.elapsed().as_secs_f32(),
            plan.total,
            plan.groups.len(),
            plan.enabled_moves(),
            plan.model
        );
        for g in &plan.groups {
            eprintln!("  {} ({} fichiers)", g.folder, g.files.len());
        }
        eprintln!("Notification : {}", plan.notification);
        assert!(plan.enabled_moves() > 0);
    }
}
