//! WhyCode — assistant de code intégré, inspiré de Claude Code.
//!
//! Le modèle NVIDIA reçoit la conversation, le dossier de travail et les
//! fichiers joints, puis répond en JSON avec un message et une liste
//! d'opérations (créer, écrire, supprimer). Les opérations ne sont appliquées
//! qu'après validation dans l'interface (ou automatiquement si l'utilisateur
//! a activé cette option). Aucun accès hors du dossier de travail n'est permis.

use crate::ai;
use crate::config::Config;
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::Sender;

#[derive(Clone, Debug)]
pub struct CodeAction {
    /// "read", "list", "create", "write", "append", "mkdir", "delete", "move", "copy"
    pub op: String,
    /// Chemin relatif au dossier de travail.
    pub path: String,
    /// Destination pour "move" et "copy".
    pub to: String,
    pub content: String,
}

impl CodeAction {
    pub fn summary(&self) -> String {
        if self.to.is_empty() {
            format!("{} · {}", self.op, self.path)
        } else {
            format!("{} · {} → {}", self.op, self.path, self.to)
        }
    }
}

#[derive(Clone, Debug)]
pub struct CodeReply {
    pub message: String,
    pub actions: Vec<CodeAction>,
    pub done: bool,
}

pub enum CodeEvent {
    /// Numéro d'étape de l'agent (1, 2, 3…).
    Step(u32),
    /// Fragment de réflexion du modèle, affiché en direct.
    Reasoning(String),
    /// Fragment du contenu JSON, conservé pour l'affichage de progression.
    Content(String),
    ActionStarted(CodeAction),
    ActionResult {
        action: CodeAction,
        ok: bool,
        detail: String,
    },
    Done(CodeReply),
    Error(String),
}

const MAX_STEPS: u32 = 6;

fn system_prompt(allow_terminal: bool) -> String {
    let mut s = String::from(
        r#"Tu es WhyCode, l'assistant de code intégré à whyfiles, un explorateur de fichiers Windows.
Tu aides l'utilisateur à créer, modifier, explorer et organiser des fichiers dans un dossier de travail.
Tu réponds toujours en français, de façon concise.

Tu fonctionnes par étapes. À chaque étape tu réponds UNIQUEMENT avec un objet JSON valide, sans balise Markdown, au format :
{"message":"ce que tu fais ou ta réponse","actions":[{"op":"read","path":"src/main.rs"}],"done":false}

Tu disposes de vrais outils : ils sont exécutés par whyfiles et leurs résultats te sont renvoyés. N'affirme jamais que tu n'as pas d'outils externes.

Actions fichiers :
- "list" : lister un dossier ("path":"src", "path":"." pour la racine)
- "read" : lire un fichier texte ("path":"fichier.txt")
- "create" : créer un nouveau fichier ("path":"page.html", "content":"contenu complet")
- "write" : remplacer le contenu d'un fichier ("path":"style.css", "content":"contenu complet")
- "append" : ajouter du texte à la fin d'un fichier ("path":"log.txt", "content":"ligne")
- "replace" : remplacer du texte ("path":"a.txt", "to":"ancien texte", "content":"nouveau texte")
- "mkdir" : créer un dossier ("path":"assets")
- "move" : déplacer/renommer ("path":"a.txt", "to":"dossier/b.txt")
- "copy" : copier ("path":"a.txt", "to":"copie.txt")
- "info" : détails d'un fichier/dossier ("path":"a.txt")
- "hash" : empreinte d'un fichier ("path":"a.exe")
- "search" : chercher des fichiers par nom ("path":".", "content":"rapport")
- "grep" : chercher du texte dans les fichiers ("path":".", "content":"TODO")

Corbeille et archives :
- "trash" : envoyer à la corbeille Windows ("path":"vieux.txt") — restaurable
- "delete_forever" : suppression définitive ("path":"vieux.txt") — irréversible
- "zip" : créer une archive ("path":"dossier", "to":"dossier.zip")
- "unzip" : extraire une archive ("path":"archive.zip", "to":"dossier")

Système et web :
- "open" : ouvrir un fichier avec l'application par défaut ("path":"notes.txt")
- "reveal" : afficher un fichier ou un dossier dans whyfiles ("path":"notes.txt") — aucune fenêtre Windows n'est ouverte
- "fetch_url" : télécharger le texte d'une page web ("path":"https://exemple.fr")
- "search_web" : recherche web DuckDuckGo ("content":"requête")

Règles :
- "path" et "to" sont TOUJOURS relatifs au dossier de travail, avec des "/" ; jamais de chemin absolu, jamais "..".
- Pour "create" et "write", "content" contient le contenu complet et définitif du fichier, jamais de diff ni de "...".
- Pour "move" et "copy", mets la destination dans "to".
- Après chaque étape, whyfiles exécute les actions et te renvoie les résultats. Utilise "read", "list", "search" ou "grep" si tu as besoin de voir avant de modifier.
- Quand la tâche est terminée, mets "done": true et résume ce qui a été fait dans "message".
- Si aucune action n'est nécessaire, renvoie "actions":[] et "done":true.
- N'invente pas le contenu d'un fichier existant : lis-le d'abord.
- Ne mets aucun texte avant ou après le JSON."#,
    );
    if allow_terminal {
        s.push_str(
            "\n- \"terminal\" : exécuter une commande Windows dans le dossier de travail (\"content\":\"commande\"). Chaque commande est confirmée par l'utilisateur avant exécution. Utilise-la pour compiler, tester ou lister avec des outils système.",
        );
    } else {
        s.push_str(
            "\n- L'outil \"terminal\" est désactivé dans les paramètres : n'essaie pas de l'utiliser.",
        );
    }
    s
}

/// Construit le chemin final d'une action en refusant toute sortie du dossier
/// de travail (chemins absolus, `..`, lettre de lecteur).
pub fn resolve(workspace: &Path, rel: &str) -> Option<PathBuf> {
    let rel = rel.trim().replace('\\', "/");
    if rel.is_empty() {
        return None;
    }
    let p = Path::new(&rel);
    if p.is_absolute() {
        return None;
    }
    let mut out = workspace.to_path_buf();
    for comp in p.components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out == workspace {
        return None;
    }
    Some(out)
}

fn read_attachment(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    if path.is_dir() {
        let mut names = Vec::new();
        if let Ok(rd) = fs::read_dir(path) {
            for (i, e) in rd.flatten().enumerate() {
                if i >= 80 {
                    names.push("…".to_string());
                    break;
                }
                let e = e;
                names.push(format!(
                    "{}{}",
                    e.file_name().to_string_lossy(),
                    if e.path().is_dir() { "/" } else { "" }
                ));
            }
        }
        return format!("--- dossier joint : {name} ---\n{}\n", names.join("\n"));
    }
    let meta = fs::metadata(path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    if size > 512 * 1024 {
        return format!("--- fichier joint : {name} ({size} octets, trop volumineux pour être inclus) ---\n");
    }
    match fs::read_to_string(path) {
        Ok(text) => {
            let mut t: String = text.chars().take(24_000).collect();
            if text.chars().count() > 24_000 {
                t.push_str("\n… (tronqué)");
            }
            format!("--- fichier joint : {name} ---\n{t}\n")
        }
        Err(_) => format!("--- fichier joint : {name} ({size} octets, binaire) ---\n"),
    }
}

fn workspace_listing(workspace: &Path) -> String {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(workspace) {
        for e in rd.flatten().take(120) {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                out.push(format!("{name}/"));
            } else {
                let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                out.push(format!("{name} ({size} o)"));
            }
        }
    }
    if out.is_empty() {
        "(dossier vide)".to_string()
    } else {
        out.join("\n")
    }
}

impl CodeAction {
    /// Une commande terminal doit toujours être validée explicitement, même
    /// quand l'application automatique est activée.
    pub fn is_terminal(&self) -> bool {
        self.op == "terminal"
    }

    /// Ouvre ou révèle un élément : action visible, jamais silencieuse.
    pub fn is_visible(&self) -> bool {
        matches!(self.op.as_str(), "open" | "reveal")
    }
}

/// Exécute une action dans le dossier de travail sans autoriser le terminal.
pub fn execute_action(workspace: &Path, action: &CodeAction) -> Result<String, String> {
    execute_action_opts(workspace, action, false)
}

/// Exécute une action. `allow_terminal` reflète le réglage utilisateur ; même
/// autorisé, l'interface demande une confirmation avant d'appeler cette
/// fonction pour une commande.
pub fn execute_action_opts(
    workspace: &Path,
    action: &CodeAction,
    allow_terminal: bool,
) -> Result<String, String> {
    // Terminal, recherche web et téléchargement d'URL n'utilisent pas de
    // chemin dans le dossier de travail : ne pas leur appliquer `resolve`,
    // sinon une commande sans "path" échoue avec « chemin interdit ».
    let needs_path = !matches!(
        action.op.as_str(),
        "terminal" | "search_web" | "fetch_url"
    );
    let list_root = matches!(action.op.as_str(), "list" | "search" | "grep")
        && matches!(action.path.trim(), "." | "" | "/");
    let path = if !needs_path || list_root {
        workspace.to_path_buf()
    } else {
        resolve(workspace, &action.path)
            .ok_or_else(|| format!("chemin interdit : {}", action.path))?
    };
    match action.op.as_str() {
        "list" => {
            let mut names = Vec::new();
            let rd = fs::read_dir(&path).map_err(|e| e.to_string())?;
            for e in rd.flatten().take(200) {
                let p = e.path();
                names.push(format!(
                    "{}{}",
                    e.file_name().to_string_lossy(),
                    if p.is_dir() { "/" } else { "" }
                ));
            }
            Ok(if names.is_empty() {
                "(dossier vide)".into()
            } else {
                names.join(", ")
            })
        }
        "read" => {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let mut t: String = text.chars().take(20_000).collect();
            if text.chars().count() > 20_000 {
                t.push_str("\n… (tronqué)");
            }
            Ok(t)
        }
        "mkdir" => {
            fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            Ok("dossier créé".into())
        }
        "trash" => {
            let n = crate::trash::to_recycle_bin(std::slice::from_ref(&path))?;
            Ok(format!("{n} élément envoyé à la corbeille"))
        }
        "delete" | "delete_forever" => {
            crate::trash::delete_permanently(&path)?;
            Ok("supprimé définitivement".into())
        }
        "append" => {
            use std::io::Write;
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| e.to_string())?;
            f.write_all(action.content.as_bytes())
                .map_err(|e| e.to_string())?;
            Ok(format!("{} octets ajoutés", action.content.len()))
        }
        "replace" => {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            if action.to.is_empty() {
                return Err("texte à remplacer vide".into());
            }
            let count = text.matches(&action.to).count();
            let updated = text.replace(&action.to, &action.content);
            fs::write(&path, updated).map_err(|e| e.to_string())?;
            Ok(format!("{count} occurrence(s) remplacée(s)"))
        }
        "move" | "copy" | "rename" => {
            let to = resolve(workspace, &action.to)
                .ok_or_else(|| format!("destination interdite : {}", action.to))?;
            if let Some(parent) = to.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if action.op == "copy" {
                if path.is_dir() {
                    copy_dir_all(&path, &to).map_err(|e| e.to_string())?;
                } else {
                    fs::copy(&path, &to).map_err(|e| e.to_string())?;
                }
                Ok(format!("copié vers {}", action.to))
            } else {
                crate::fsutil::move_file(&path, &to).map_err(|e| e.to_string())?;
                Ok(format!("déplacé vers {}", action.to))
            }
        }
        "info" => file_info(&path),
        "hash" => hash_file(&path),
        "search" => {
            let needle = action.content.to_lowercase();
            let mut hits = Vec::new();
            walk(&path, 0, &mut |p| {
                if hits.len() >= 200 {
                    return;
                }
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if name.contains(&needle) {
                    hits.push(rel_display(workspace, p));
                }
            });
            Ok(if hits.is_empty() {
                "aucun fichier trouvé".into()
            } else {
                hits.join("\n")
            })
        }
        "grep" => {
            let needle = action.content.to_lowercase();
            if needle.is_empty() {
                return Err("texte recherché vide".into());
            }
            let mut hits = Vec::new();
            walk(&path, 0, &mut |p| {
                if hits.len() >= 200 || !p.is_file() {
                    return;
                }
                if fs::metadata(p).map(|m| m.len()).unwrap_or(0) > 512 * 1024 {
                    return;
                }
                let Ok(text) = fs::read_to_string(p) else {
                    return;
                };
                for (i, line) in text.lines().enumerate() {
                    if line.to_lowercase().contains(&needle) {
                        hits.push(format!(
                            "{}:{}: {}",
                            rel_display(workspace, p),
                            i + 1,
                            line.trim()
                        ));
                        if hits.len() >= 200 {
                            return;
                        }
                    }
                }
            });
            Ok(if hits.is_empty() {
                "aucune correspondance".into()
            } else {
                hits.join("\n")
            })
        }
        "unzip" => {
            if !crate::archive::is_zip(&path) {
                return Err("ce fichier n'est pas une archive ZIP".into());
            }
            let dest = if action.to.trim().is_empty() {
                crate::archive::default_dest(&path)
            } else {
                resolve(workspace, &action.to)
                    .ok_or_else(|| format!("destination interdite : {}", action.to))?
            };
            let (files, bytes) = crate::archive::extract(&path, &dest)?;
            Ok(format!(
                "{files} fichier(s) extrait(s), {:.1} Mo → {}",
                bytes as f64 / 1_048_576.0,
                dest.display()
            ))
        }
        "zip" => {
            let dest = if action.to.trim().is_empty() {
                let stem = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "archive".into());
                path.with_file_name(format!("{stem}.zip"))
            } else {
                resolve(workspace, &action.to)
                    .ok_or_else(|| format!("destination interdite : {}", action.to))?
            };
            let (files, bytes) = zip_path(&path, &dest)?;
            Ok(format!(
                "{files} fichier(s) archivé(s), {:.1} Mo → {}",
                bytes as f64 / 1_048_576.0,
                rel_display(workspace, &dest)
            ))
        }
        "open" => {
            if path.is_dir() {
                // Aucune fenêtre de l'explorateur Windows n'est ouverte :
                // le dossier est simplement signalé à l'interface.
                Ok(format!("dossier : {}", path.display()))
            } else {
                open::that(&path).map_err(|e| e.to_string())?;
                Ok(format!("ouvert : {}", path.display()))
            }
        }
        "reveal" => {
            let target = if path.is_dir() {
                path.clone()
            } else {
                path.parent().unwrap_or(&path).to_path_buf()
            };
            // L'interface affiche le dossier dans un onglet de whyfiles.
            Ok(format!("affiché dans whyfiles : {}", target.display()))
        }
        "fetch_url" => {
            let url = action.path.trim();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("URL invalide (http/https attendu)".into());
            }
            let body = http_get(url)?;
            Ok(strip_html(&body, 24_000))
        }
        "search_web" => {
            let query = if action.content.trim().is_empty() {
                action.path.trim()
            } else {
                action.content.trim()
            };
            if query.is_empty() {
                return Err("requête vide".into());
            }
            web_search(query)
        }
        "terminal" => {
            if !allow_terminal {
                return Err("l'outil terminal est désactivé dans les paramètres".into());
            }
            run_terminal(workspace, &action.content)
        }
        _ => {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&path, action.content.as_bytes()).map_err(|e| e.to_string())?;
            Ok(format!("{} octets écrits", action.content.len()))
        }
    }
}

fn file_info(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let kind = if meta.is_dir() { "dossier" } else { "fichier" };
    let modified = meta
        .modified()
        .ok()
        .map(|t| {
            let d = t
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            format!("{} s (epoch)", d.as_secs())
        })
        .unwrap_or_else(|| "inconnue".into());
    Ok(format!(
        "{kind} · {} · {} octets · modifié : {modified}{}",
        path.display(),
        meta.len(),
        if meta.permissions().readonly() {
            " · lecture seule"
        } else {
            ""
        }
    ))
}

fn hash_file(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        for b in &buf[..n] {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        total += n as u64;
    }
    Ok(format!("FNV-1a 64 : {hash:016x} ({total} octets)"))
}

fn rel_display(workspace: &Path, p: &Path) -> String {
    p.strip_prefix(workspace)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Parcourt récursivement sans suivre les liens symboliques et avec des
/// limites strictes pour éviter les arborescences infinies.
fn walk(dir: &Path, depth: usize, f: &mut impl FnMut(&Path)) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut count = 0;
    for e in rd.flatten() {
        count += 1;
        if count > 5000 {
            return;
        }
        let p = e.path();
        f(&p);
        if p.is_dir() {
            let is_link = fs::symlink_metadata(&p)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if !is_link {
                walk(&p, depth + 1, f);
            }
        }
    }
}

fn copy_dir_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            copy_dir_all(&p, &dest)?;
        } else {
            fs::copy(&p, &dest)?;
        }
    }
    Ok(())
}

fn zip_path(src: &Path, dest: &Path) -> Result<(usize, u64), String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let file = fs::File::create(dest).map_err(|e| format!("{} : {e}", dest.display()))?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let base = if src.is_dir() {
        src.parent().unwrap_or(src).to_path_buf()
    } else {
        src.parent().unwrap_or(src).to_path_buf()
    };
    let mut files = 0usize;
    let mut bytes = 0u64;
    if src.is_file() {
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "fichier".into());
        let data = fs::read(src).map_err(|e| e.to_string())?;
        zw.start_file(name, opts).map_err(|e| e.to_string())?;
        zw.write_all(&data).map_err(|e| e.to_string())?;
        files += 1;
        bytes += data.len() as u64;
    } else {
        let mut list: Vec<PathBuf> = Vec::new();
        walk(src, 0, &mut |p| list.push(p.to_path_buf()));
        for p in list {
            let rel = p.strip_prefix(&base).unwrap_or(&p);
            let name = rel.to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                zw.add_directory(format!("{name}/"), opts)
                    .map_err(|e| e.to_string())?;
            } else {
                let data = fs::read(&p).map_err(|e| e.to_string())?;
                zw.start_file(name, opts).map_err(|e| e.to_string())?;
                zw.write_all(&data).map_err(|e| e.to_string())?;
                files += 1;
                bytes += data.len() as u64;
            }
        }
    }
    zw.finish().map_err(|e| e.to_string())?;
    Ok((files, bytes))
}

fn http_get(url: &str) -> Result<String, String> {
    use std::io::Read;
    let resp = ureq::get(url)
        .set("User-Agent", "Mozilla/5.0 whyfiles/1.4")
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|e| format!("requête web impossible : {e}"))?;
    let mut body = String::new();
    resp.into_reader()
        .take(2 * 1024 * 1024)
        .read_to_string(&mut body)
        .map_err(|e| e.to_string())?;
    Ok(body)
}

fn strip_html(html: &str, max: usize) -> String {
    let mut out = String::with_capacity(html.len().min(max));
    let mut in_tag = false;
    let mut last_space = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            _ if in_tag => {}
            '&' => {
                out.push(' ');
            }
            c if c.is_whitespace() => {
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            c => {
                out.push(c);
                last_space = false;
            }
        }
        if out.chars().count() >= max {
            break;
        }
    }
    out.trim().to_string()
}

fn web_search(query: &str) -> Result<String, String> {
    let encoded: String = query
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => c.to_string(),
            ' ' => "+".to_string(),
            c => {
                let mut s = String::new();
                for b in c.to_string().as_bytes() {
                    s.push_str(&format!("%{b:02X}"));
                }
                s
            }
        })
        .collect();
    let html = http_get(&format!("https://html.duckduckgo.com/html/?q={encoded}"))?;
    // Extraction légère : titres et liens des résultats.
    let mut out = Vec::new();
    for chunk in html.split("result__a").skip(1).take(10) {
        let Some(href_start) = chunk.find("href=\"") else {
            continue;
        };
        let rest = &chunk[href_start + 6..];
        let Some(href_end) = rest.find('"') else {
            continue;
        };
        let href = rest[..href_end].replace("&amp;", "&");
        let link = href
            .split("uddg=")
            .nth(1)
            .and_then(|s| s.split('&').next())
            .map(|s| url_decode(s))
            .unwrap_or(href);
        let title = strip_html(chunk.split('>').nth(1).unwrap_or("").split("</a>").next().unwrap_or(""), 200);
        if title.is_empty() {
            continue;
        }
        out.push(format!("- {title}\n  {link}"));
    }
    if out.is_empty() {
        Ok(format!(
            "Aucun résultat lisible trouvé pour « {query} ». Page brute :\n{}",
            strip_html(&html, 4000)
        ))
    } else {
        Ok(out.join("\n"))
    }
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Décode la sortie d'une commande `cmd` : UTF-16LE avec BOM, UTF-8 valide,
/// puis page de code OEM (accents de la console), et enfin Latin-1. Sans ce
/// repli, « é » arrivait comme un octet 0x82 et disparaissait à l'affichage.
fn decode_cmd_output(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::MultiByteToWideChar;
        // 1 = CP_OEMCP : page de code de la console (850 en français).
        const CP_OEM: u32 = 1;
        unsafe {
            let len = MultiByteToWideChar(
                CP_OEM,
                0,
                bytes.as_ptr(),
                bytes.len() as i32,
                std::ptr::null_mut(),
                0,
            );
            if len > 0 {
                let mut buf = vec![0u16; len as usize];
                let n = MultiByteToWideChar(
                    CP_OEM,
                    0,
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    buf.as_mut_ptr(),
                    len,
                );
                if n > 0 {
                    buf.truncate(n as usize);
                    return String::from_utf16_lossy(&buf);
                }
            }
        }
    }
    bytes.iter().map(|&b| b as char).collect()
}

/// Exécute une commande avec un délai maximum de 30 secondes et une sortie
/// limitée. La sortie passe par un fichier temporaire pour éviter tout
/// blocage sur un tube plein.
fn run_terminal(workspace: &Path, command: &str) -> Result<String, String> {
    if command.trim().is_empty() {
        return Err("commande vide".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let tmp = std::env::temp_dir().join(format!(
            "whyfiles-term-{}.log",
            std::process::id()
        ));
        // La sortie est redirigée par le processus lui-même, jamais par une
        // chaîne `> "chemin"` passée à cmd : Rust échappe les guillemets avec
        // des antislashs que cmd ne comprend pas, ce qui faisait échouer toute
        // commande avec « La syntaxe du nom de fichier… est incorrecte ».
        let out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        // `chcp 65001` force cmd à écrire en UTF-8 : les accents des
        // commandes et des sorties restent lisibles.
        let full = format!("chcp 65001 >nul & {command}");
        let mut child = Command::new("cmd")
            .arg("/C")
            // La commande du modèle est transmise telle quelle (sans
            // ré-échappement des guillemets).
            .raw_arg(&full)
            .current_dir(workspace)
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err))
            .spawn()
            .map_err(|e| e.to_string())?;
        let start = std::time::Instant::now();
        let mut timed_out = false;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if start.elapsed() > std::time::Duration::from_secs(30) {
                        let _ = child.kill();
                        timed_out = true;
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(120));
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let status = child.wait().ok();
        let raw = fs::read(&tmp)
            .map(|b| decode_cmd_output(&b))
            .unwrap_or_default();
        let _ = fs::remove_file(&tmp);
        let mut body: String = raw.chars().take(8000).collect();
        if raw.chars().count() > 8000 {
            body.push_str("\n… (sortie tronquée)");
        }
        let code = status.and_then(|s| s.code()).unwrap_or(-1);
        if timed_out {
            return Err(format!(
                "commande interrompue après 30 s.\n{body}"
            ));
        }
        if code == 0 {
            Ok(if body.trim().is_empty() {
                "commande terminée (aucune sortie)".into()
            } else {
                body
            })
        } else {
            Err(format!("code de sortie {code}\n{body}"))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (workspace, command);
        Err("terminal disponible uniquement sous Windows".into())
    }
}

/// Lance une session WhyCode dans un thread séparé.
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    cfg: Config,
    workspace: PathBuf,
    question: String,
    attachments: Vec<PathBuf>,
    transcript: String,
    auto_apply: bool,
    show_thinking: bool,
    tx: Sender<CodeEvent>,
) {
    std::thread::spawn(move || {
        let mut attached = String::new();
        for p in &attachments {
            attached.push_str(&read_attachment(p));
        }
        if attached.is_empty() {
            attached.push_str("(aucun fichier joint)\n");
        }
        let listing = workspace_listing(&workspace);

        let mut prompt = format!(
            "Dossier de travail : {workspace}\n\nContenu du dossier :\n{listing}\n\nFichiers joints par l'utilisateur :\n{attached}\n\nConversation récente :\n{transcript}\n\nNouvelle demande de l'utilisateur :\n{question}\n\nRéponds uniquement avec l'objet JSON de l'étape 1.",
            workspace = workspace.display(),
        );

        let system = system_prompt(cfg.code_allow_terminal);
        let mut final_message = String::new();
        for step in 1..=MAX_STEPS {
            let _ = tx.send(CodeEvent::Step(step));
            let text = match ai::complete_stream(
                &cfg,
                &system,
                &prompt,
                6144,
                show_thinking,
                |part| match part {
                    ai::StreamPart::Reasoning(s) => {
                        let _ = tx.send(CodeEvent::Reasoning(s));
                    }
                    ai::StreamPart::Content(s) => {
                        let _ = tx.send(CodeEvent::Content(s));
                    }
                },
            ) {
                Ok(t) => t,
                Err(err) => {
                    let _ = tx.send(CodeEvent::Error(err));
                    return;
                }
            };

            let Some(parsed) = parse_reply(&text) else {
                let _ = tx.send(CodeEvent::Done(CodeReply {
                    message: text.trim().to_string(),
                    actions: Vec::new(),
                    done: true,
                }));
                return;
            };
            if !parsed.message.trim().is_empty() {
                final_message = parsed.message.clone();
            }

            // Sans exécution automatique, on s'arrête et on laisse l'utilisateur
            // valider le premier lot d'actions. Une commande terminal n'est
            // jamais exécutée automatiquement.
            let has_terminal = parsed.actions.iter().any(|a| a.is_terminal());
            if parsed.actions.is_empty() || !auto_apply || has_terminal {
                let _ = tx.send(CodeEvent::Done(parsed));
                return;
            }

            let mut observations = String::new();
            for action in &parsed.actions {
                let _ = tx.send(CodeEvent::ActionStarted(action.clone()));
                match execute_action_opts(&workspace, action, cfg.code_allow_terminal) {
                    Ok(detail) => {
                        let _ = tx.send(CodeEvent::ActionResult {
                            action: action.clone(),
                            ok: true,
                            detail: detail.clone(),
                        });
                        observations.push_str(&format!(
                            "- {} → OK : {}\n",
                            action.summary(),
                            detail
                        ));
                    }
                    Err(err) => {
                        let _ = tx.send(CodeEvent::ActionResult {
                            action: action.clone(),
                            ok: false,
                            detail: err.clone(),
                        });
                        observations.push_str(&format!(
                            "- {} → ERREUR : {}\n",
                            action.summary(),
                            err
                        ));
                    }
                }
            }

            if parsed.done {
                let _ = tx.send(CodeEvent::Done(CodeReply {
                    message: if final_message.trim().is_empty() {
                        "Terminé.".to_string()
                    } else {
                        final_message.clone()
                    },
                    actions: Vec::new(),
                    done: true,
                }));
                return;
            }

            prompt.push_str(&format!(
                "\n\n--- Étape {step} terminée ---\nTa réponse :\n{text}\n\nRésultats des actions exécutées :\n{observations}\n\nContinue la tâche. Réponds de nouveau avec l'objet JSON de l'étape {next}. Mets \"done\": true quand tout est terminé.",
                step = step,
                text = text,
                observations = observations,
                next = step + 1,
            ));
        }

        let _ = tx.send(CodeEvent::Done(CodeReply {
            message: if final_message.trim().is_empty() {
                format!("J'ai atteint la limite de {MAX_STEPS} étapes.")
            } else {
                final_message
            },
            actions: Vec::new(),
            done: true,
        }));
    });
}

fn extract_json(text: &str) -> Option<Value> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&text[start..=end]).ok()
}

pub fn parse_reply(text: &str) -> Option<CodeReply> {
    let value = extract_json(text)?;
    let message = value
        .get("message")
        .or_else(|| value.get("reply"))
        .or_else(|| value.get("response"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut actions = Vec::new();
    if let Some(list) = value
        .get("actions")
        .or_else(|| value.get("operations"))
        .or_else(|| value.get("files"))
        .and_then(|v| v.as_array())
    {
        for item in list {
            let Some(obj) = item.as_object() else { continue };
            let raw_op = obj
                .get("op")
                .or_else(|| obj.get("action"))
                .or_else(|| obj.get("type"))
                .and_then(|v| v.as_str())
                .unwrap_or("write")
                .to_lowercase();
            let op = match raw_op.as_str() {
                "create" | "creer" | "créer" | "new" | "nouveau" => "create",
                "mkdir" | "dossier" | "folder" | "create_dir" => "mkdir",
                "delete" | "remove" | "supprimer" | "rm" => "trash",
                "delete_forever" | "supprimer_definitivement" | "erase" => "delete_forever",
                "trash" | "corbeille" | "recycle" | "recycler" => "trash",
                "read" | "lire" | "read_file" => "read",
                "list" | "ls" | "lister" | "dir" => "list",
                "append" | "ajouter" | "add" => "append",
                "replace" | "remplacer" | "substituer" => "replace",
                "move" | "deplacer" | "déplacer" | "rename" | "renommer" => "move",
                "copy" | "copier" | "duplicate" => "copy",
                "info" | "stat" | "details" => "info",
                "hash" | "empreinte" | "checksum" | "sha" => "hash",
                "search" | "chercher" | "find" | "trouver" => "search",
                "grep" | "grep_text" | "chercher_texte" => "grep",
                "zip" | "compresse" | "compresser" | "archive" => "zip",
                "unzip" | "extract" | "extraire" | "decompresser" => "unzip",
                "open" | "ouvrir" | "open_file" | "lancer" => "open",
                "reveal" | "explorer" | "afficher" | "montrer" => "reveal",
                "fetch_url" | "fetch" | "http" | "telecharger" => "fetch_url",
                "search_web" | "web" | "recherche_web" | "internet" => "search_web",
                "terminal" | "shell" | "cmd" | "powershell" | "executer" => "terminal",
                _ => "write",
            }
            .to_string();
            let path = obj
                .get("path")
                .or_else(|| obj.get("file"))
                .or_else(|| obj.get("name"))
                .or_else(|| obj.get("url"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let content = obj
                .get("content")
                .or_else(|| obj.get("text"))
                .or_else(|| obj.get("code"))
                .or_else(|| obj.get("command"))
                .or_else(|| obj.get("query"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            // Une recherche web ou une commande peut se passer de "path".
            if path.is_empty()
                && !matches!(op.as_str(), "search_web" | "terminal")
            {
                continue;
            }
            let to = obj
                .get("to")
                .or_else(|| obj.get("destination"))
                .or_else(|| obj.get("target"))
                .or_else(|| obj.get("old"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            actions.push(CodeAction {
                op,
                path,
                to,
                content,
            });
        }
    }
    if message.trim().is_empty() && actions.is_empty() {
        return None;
    }
    let done = value
        .get("done")
        .and_then(|v| v.as_bool())
        .unwrap_or(actions.is_empty());
    Some(CodeReply {
        message,
        actions,
        done,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn parse_move_copy_and_done() {
        let r = parse_reply(
            r#"{"message":"Je range.","actions":[{"op":"rename","path":"a.txt","to":"b.txt"},{"op":"copier","path":"a.txt","to":"copie.txt"},{"op":"list","path":"."}],"done":true}"#,
        )
        .unwrap();
        assert_eq!(r.actions[0].op, "move");
        assert_eq!(r.actions[0].to, "b.txt");
        assert_eq!(r.actions[1].op, "copy");
        assert!(r.done);
    }

    #[test]
    fn executes_file_operations() {
        let ws = std::env::temp_dir().join("whycode-ops-test");
        let _ = fs::remove_dir_all(&ws);
        fs::create_dir_all(&ws).unwrap();
        let act = |op: &str, path: &str, to: &str, content: &str| CodeAction {
            op: op.into(),
            path: path.into(),
            to: to.into(),
            content: content.into(),
        };
        execute_action(&ws, &act("create", "a.txt", "", "bonjour")).unwrap();
        execute_action(&ws, &act("append", "a.txt", "", " !")).unwrap();
        execute_action(&ws, &act("mkdir", "sous", "", "")).unwrap();
        execute_action(&ws, &act("copy", "a.txt", "sous/copie.txt", "")).unwrap();
        execute_action(&ws, &act("move", "a.txt", "sous/b.txt", "")).unwrap();
        let text = execute_action(&ws, &act("read", "sous/b.txt", "", "")).unwrap();
        assert_eq!(text, "bonjour !");
        let list = execute_action(&ws, &act("list", "sous", "", "")).unwrap();
        assert!(list.contains("b.txt") && list.contains("copie.txt"));
        execute_action(&ws, &act("delete", "sous", "", "")).unwrap();
        assert!(!ws.join("sous").exists());
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn parse_actions() {
        let r = parse_reply(
            r#"{"message":"Je crée la page.","actions":[{"op":"create","path":"index.html","content":"<h1>Bonjour</h1>"},{"op":"mkdir","path":"css"}]}"#,
        )
        .unwrap();
        assert_eq!(r.actions.len(), 2);
        assert_eq!(r.actions[0].op, "create");
        assert_eq!(r.actions[1].op, "mkdir");
    }

    #[test]
    fn parse_markdown_fence() {
        let r = parse_reply("Voici :\n```json\n{\"message\":\"ok\",\"actions\":[]}\n```").unwrap();
        assert_eq!(r.message, "ok");
    }

    #[test]
    fn parse_new_tools() {
        let r = parse_reply(
            r#"{"message":"Outils.","actions":[
                {"op":"trash","path":"vieux.txt"},
                {"op":"unzip","path":"a.zip","to":"a"},
                {"op":"zip","path":"dossier"},
                {"op":"search","path":".","content":"rapport"},
                {"op":"grep","path":".","content":"TODO"},
                {"op":"replace","path":"a.txt","to":"ancien","content":"nouveau"},
                {"op":"search_web","content":"rust egui"},
                {"op":"terminal","content":"cargo test"}
            ],"done":true}"#,
        )
        .unwrap();
        let ops: Vec<&str> = r.actions.iter().map(|a| a.op.as_str()).collect();
        assert_eq!(
            ops,
            [
                "trash", "unzip", "zip", "search", "grep", "replace", "search_web", "terminal"
            ]
        );
        assert!(r.actions[7].is_terminal());
        assert_eq!(r.actions[5].to, "ancien");
        assert_eq!(r.actions[5].content, "nouveau");
    }

    #[test]
    fn terminal_without_path_is_not_rejected() {
        // Régression : le terminal n'a pas de "path", il ne doit pas passer
        // par resolve() ni renvoyer « chemin interdit ».
        let action = CodeAction {
            op: "terminal".into(),
            path: String::new(),
            to: String::new(),
            content: "echo bonjour".into(),
        };
        let err = execute_action_opts(&std::env::temp_dir(), &action, false).unwrap_err();
        assert!(err.contains("désactivé"), "erreur inattendue : {err}");
    }

    #[test]
    fn reveal_stays_inside_the_app() {
        // Révéler un élément ne doit jamais lancer l'explorateur Windows :
        // l'interface ouvre le dossier dans un onglet de whyfiles.
        let ws = std::env::temp_dir();
        let name = format!("whyfiles-reveal-{}.txt", std::process::id());
        let file = ws.join(&name);
        std::fs::write(&file, "test").unwrap();
        let action = CodeAction {
            op: "reveal".into(),
            path: name,
            to: String::new(),
            content: String::new(),
        };
        let out = execute_action_opts(&ws, &action, false).unwrap();
        assert!(out.contains("whyfiles"), "sortie inattendue : {out}");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn open_directory_does_not_launch_explorer() {
        let ws = std::env::temp_dir();
        let name = format!("whyfiles-open-{}", std::process::id());
        let sub = ws.join(&name);
        std::fs::create_dir_all(&sub).unwrap();
        let action = CodeAction {
            op: "open".into(),
            path: name,
            to: String::new(),
            content: String::new(),
        };
        let out = execute_action_opts(&ws, &action, false).unwrap();
        assert!(out.starts_with("dossier"), "sortie inattendue : {out}");
        let _ = std::fs::remove_dir(&sub);
    }

    #[test]
    fn resolve_blocks_escape() {
        let ws = Path::new("C:\\work");
        assert!(resolve(ws, "../secret.txt").is_none());
        assert!(resolve(ws, "C:\\Windows\\x.txt").is_none());
        assert_eq!(
            resolve(ws, "src/main.rs").unwrap(),
            PathBuf::from("C:\\work").join("src").join("main.rs")
        );
    }

    /// Test réel de modification d'un fichier joint.
    #[test]
    #[ignore]
    fn live_modify_attached() {
        let cfg = Config::load();
        let ws = std::env::temp_dir().join("whycode-live-test");
        let _ = fs::create_dir_all(&ws);
        let note = ws.join("note.txt");
        let _ = fs::write(&note, "Version 1\n");
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(
            cfg,
            ws,
            "Ajoute une ligne « Bonjour WhyCode » à la fin de note.txt, garde le reste.".into(),
            vec![note],
            String::new(),
            false,
            true,
            tx,
        );
        let result = loop {
            match rx.recv_timeout(Duration::from_secs(180)) {
                Ok(CodeEvent::Done(reply)) => break reply,
                Ok(CodeEvent::Error(e)) => panic!("erreur : {e}"),
                Ok(_) => {}
                Err(e) => panic!("aucune réponse : {e}"),
            }
        };
        eprintln!("message: {}", result.message);
        for a in &result.actions {
            eprintln!("action: {} {} => {}", a.op, a.path, a.content);
        }
        assert!(result.actions.iter().any(|a| {
            (a.content.contains("Bonjour WhyCode") && a.content.contains("Version 1"))
                || (a.op == "append" && a.content.contains("Bonjour WhyCode"))
        }));
    }

    /// Test réel d'une tâche autonome (actions exécutées par l'agent).
    ///   cargo test --release live_autonomous_create -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_autonomous_create() {
        let cfg = Config::load();
        assert!(!cfg.api_key.trim().is_empty(), "aucune clé dans la config");
        let ws = std::env::temp_dir().join("whycode-auto-test");
        let _ = fs::remove_dir_all(&ws);
        fs::create_dir_all(&ws).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(
            cfg,
            ws.clone(),
            "Crée un dossier notes et un fichier notes/idee.txt contenant : penser à ranger".into(),
            Vec::new(),
            String::new(),
            true,
            false,
            tx,
        );
        let mut executed = 0usize;
        loop {
            match rx.recv_timeout(Duration::from_secs(240)) {
                Ok(CodeEvent::ActionResult { .. }) => executed += 1,
                Ok(CodeEvent::Done(_)) => break,
                Ok(CodeEvent::Error(e)) => panic!("erreur : {e}"),
                Ok(_) => {}
                Err(e) => panic!("aucune réponse : {e}"),
            }
        }
        assert!(executed > 0, "aucune action exécutée");
        let text = fs::read_to_string(ws.join("notes/idee.txt")).unwrap();
        assert!(text.contains("ranger"), "contenu inattendu : {text}");
        let _ = fs::remove_dir_all(&ws);
    }

    /// Test réel de WhyCode avec la clé NVIDIA enregistrée.
    ///   cargo test --release live_create_file -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_create_file() {
        let cfg = Config::load();
        assert!(!cfg.api_key.trim().is_empty(), "aucune clé dans la config");
        let ws = std::env::temp_dir().join("whycode-live-test");
        let _ = fs::create_dir_all(&ws);
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(
            cfg,
            ws,
            "Crée un fichier bonjour.txt contenant exactement : Bonjour WhyCode".into(),
            Vec::new(),
            String::new(),
            false,
            true,
            tx,
        );
        let result = loop {
            match rx.recv_timeout(Duration::from_secs(180)) {
                Ok(CodeEvent::Done(reply)) => break reply,
                Ok(CodeEvent::Error(e)) => panic!("erreur : {e}"),
                Ok(_) => {}
                Err(e) => panic!("aucune réponse : {e}"),
            }
        };
        eprintln!("message: {}", result.message);
        for a in &result.actions {
            eprintln!("action: {} {} ({} octets)", a.op, a.path, a.content.len());
        }
        assert!(!result.actions.is_empty());
        assert!(result
            .actions
            .iter()
            .any(|a| a.path.to_lowercase().contains("bonjour")));
    }

    #[cfg(windows)]
    #[test]
    fn terminal_runs_quoted_and_accented_commands() {
        // Regression : la sortie etait redirigee par une chaine passee a cmd,
        // dont les guillemets echappes par Rust faisaient echouer toutes les
        // commandes ("syntaxe du nom de fichier").
        let ws = std::env::temp_dir();
        let out = run_terminal(&ws, "echo bonjour").unwrap();
        assert!(out.contains("bonjour"), "sortie : {out}");
        let out = run_terminal(&ws, "echo \"bonjour le monde\"").unwrap();
        assert!(out.contains("bonjour le monde"), "sortie : {out}");
        let out = run_terminal(&ws, "echo op\u{e9}rationnel").unwrap();
        assert!(out.contains("op\u{e9}rationnel"), "sortie : {out}");
        let err = run_terminal(&ws, "exit /b 3").unwrap_err();
        assert!(err.contains("code de sortie 3"), "erreur : {err}");
        assert!(run_terminal(&ws, "   ").is_err());
    }
}