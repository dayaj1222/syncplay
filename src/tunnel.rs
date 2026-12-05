use std::{
    io::{self, BufRead, BufReader},
    process::{Child, Command, Stdio},
};

pub struct Tunnel {
    child: Child,
    url: String,
}

#[allow(dead_code)]
impl Tunnel {
    pub fn new(local_url: &str) -> io::Result<Self> {
        let mut child = Command::new("cloudflared")
            .arg("tunnel")
            .arg("--url")
            .arg(local_url)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let stdout = child.stderr.take().expect("stdout should be piped");
        let reader = BufReader::new(stdout);

        let mut url = String::new();

        for line in reader.lines() {
            let line = line?;

            let url_part = line
                .split_whitespace()
                .find(|s| s.starts_with("https://") && s.contains("trycloudflare.com"))
                .unwrap_or("");
            if url_part.contains("trycloudflare.com") {
                url = url_part.to_string();
                break;
            }
        }

        if url.is_empty() {
            let _ = child.kill();
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "no cloudflared URL produced",
            ));
        }

        Ok(Tunnel { child, url })
    }

    pub fn kill(&mut self) -> io::Result<()> {
        self.child.kill()?;
        Ok(())
    }

    pub fn url(&self) -> &str {
        &self.url
    }
}
