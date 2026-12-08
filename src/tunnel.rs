use std::{
    io::{self, BufRead, BufReader},
    process::{Child, Command, Stdio},
    thread,
};

pub struct Tunnel {
    child: Child,
    url: String,
}

impl Tunnel {
    pub fn new(local_url: &str) -> io::Result<Self> {
        let mut child = Command::new("cloudflared")
            .arg("tunnel")
            .arg("--url")
            .arg(local_url)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;

        let stderr = child.stderr.take().expect("stderr should be piped");
        let mut lines = BufReader::new(stderr).lines();

        let mut url = String::new();

        for line in lines.by_ref() {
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

        // Keep reading logs, otherwise cloudflared writes into a closed pipe.
        thread::spawn(move || lines.for_each(drop));

        Ok(Tunnel { child, url })
    }

    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
