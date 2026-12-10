//! FTP publishing (KompoZer's "Publish") on a background thread.

use crate::app::App;
use std::sync::mpsc;

pub enum FtpMsg {
    Status(String),
    Done(bool, String),
    List(Vec<String>),
}

pub fn publish(app: &mut App, ctx: &egui::Context) {
    if app.ftp.busy {
        return;
    }
    let host = app.ftp.host.trim().to_string();
    let port: u16 = app.ftp.port.trim().parse().unwrap_or(21);
    let user = app.ftp.user.trim().to_string();
    let pass = app.ftp.pass.clone();
    let dir = app.ftp.dir.trim().trim_end_matches('/').to_string();
    if host.is_empty() || user.is_empty() {
        app.ftp.status = Some("Host and user name are required".into());
        app.ftp.ok = false;
        return;
    }
    let html = crate::html::to_html(&app.doc);
    let name = app
        .path
        .as_deref()
        .and_then(|p| p.rsplit('/').next())
        .unwrap_or("index.html")
        .to_string();
    let (tx, rx) = mpsc::channel::<FtpMsg>();
    app.ftp.busy = true;
    app.ftp.status = Some("Connecting...".into());
    let ctx2 = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(FtpMsg::Status(format!("Connecting to {}...", host)));
        let result = (|| -> Result<String, String> {
            let mut ftp = suppaftp::FtpStream::connect((host.as_str(), port))
                .map_err(|e| format!("connect: {}", e))?;
            ftp.login(&user, &pass)
                .map_err(|e| format!("login: {}", e))?;
            let _ = ftp.set_mode(suppaftp::types::Mode::Passive);
            if !dir.is_empty() && dir != "/" {
                let _ = ftp.cwd(&dir);
                let _ = ftp.mkdir(&dir);
                let _ = ftp.cwd(&dir);
            }
            let _ = tx.send(FtpMsg::Status(format!("Uploading {}...", name)));
            let mut payload = html.as_bytes();
            ftp.put_file(&name, &mut payload)
                .map_err(|e| format!("upload: {}", e))?;
            // list remote dir for the Site Manager remote tab
            if let Ok(list) = ftp.list(None) {
                let mut names: Vec<String> = list
                    .iter()
                    .filter_map(|l| remote_name(l))
                    .collect();
                names.sort();
                let _ = tx.send(FtpMsg::List(names));
            }
            let _ = ftp.quit();
            Ok(format!("Published {} to {}{}", name, host, dir))
        })();
        match result {
            Ok(msg) => {
                let _ = tx.send(FtpMsg::Done(true, msg));
            }
            Err(e) => {
                let _ = tx.send(FtpMsg::Done(false, e));
            }
        }
        ctx2.request_repaint();
    });
    app.ftp.busy = false;
    app.ftp.pending = Some(rx);
}

fn remote_name(line: &str) -> Option<String> {
    // unix ls -l style: last token is name; skip . and ..
    let name = line.split_whitespace().last()?.to_string();
    if name == "." || name == ".." {
        return None;
    }
    Some(name)
}

pub fn poll(app: &mut App) {
    let rx = match app.ftp.pending.take() {
        Some(r) => r,
        None => return,
    };
    while let Ok(msg) = rx.try_recv() {
        match msg {
            FtpMsg::Status(s) => app.ftp.status = Some(s),
            FtpMsg::Done(ok, s) => {
                app.ftp.status = Some(s.clone());
                app.ftp.ok = ok;
                app.toast_now(&s);
            }
            FtpMsg::List(l) => {
                app.ftp.remote = l;
            }
        }
    }
    app.ftp.pending = Some(rx);
}
