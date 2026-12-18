use super::Error;
use zeroize::Zeroizing;

pub(super) struct Asset(&'static str, &'static str);
impl Asset {
    pub fn parse(line: &[u8]) -> Result<Self, Error> {
        Ok(match line {
            b"GET / HTTP/1.1" => Self("text/html; charset=utf-8", include_str!("owner.html")),
            b"GET /owner.js HTTP/1.1" => Self("text/javascript", include_str!("owner.js")),
            b"GET /owner.css HTTP/1.1" => Self("text/css", include_str!("owner.css")),
            b"GET /atomos.svg HTTP/1.1" => {
                Self("image/svg+xml", include_str!("../../../assets/atomos.svg"))
            }
            _ => return Err(Error::Denied),
        })
    }

    pub fn reply(self) -> Zeroizing<Vec<u8>> {
        let (mime, data) = (self.0, self.1);
        Zeroizing::new(
            format!(
                concat!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
                    "Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n",
                    "Referrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\n",
                    "Cross-Origin-Resource-Policy: same-origin\r\n",
                    "Content-Security-Policy: default-src 'none'; script-src 'self'; ",
                    "style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; ",
                    "form-action 'none'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{}"
                ),
                mime,
                data.len(),
                data
            )
            .into_bytes(),
        )
    }
}
