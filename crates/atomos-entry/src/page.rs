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

    pub fn reply(self, workspace: bool, chat: bool, controls: bool) -> Zeroizing<Vec<u8>> {
        let (mime, data) = (self.0, self.1);
        #[cfg(not(feature = "browser-session"))]
        let _ = workspace;
        let html;
        let data = match (chat, mime) {
            (_, "text/html; charset=utf-8") => {
                let signed="<p>This session verifies owner access only. Project chat and AI requests are unavailable.</p>";
                #[cfg(feature = "offline-chat")]
                let signed = if chat {
                    include_str!("chat.html")
                } else {
                    signed
                };
                #[cfg(feature = "browser-session")]
                let signed = if workspace {
                    include_str!("workspace.html")
                } else {
                    signed
                };
                let page = data.replace("<!--signed-->", signed);
                #[cfg(feature = "browser-session")]
                let unlock = include_str!("unlock.html");
                #[cfg(not(feature = "browser-session"))]
                let unlock = "";
                #[cfg(feature = "browser-session")]
                let page = if workspace {
                    page.replace("Owner access · AtomOS", "Projects · AtomOS")
                } else {
                    page
                };
                html = page.replace("<!--unlock-->", if controls { unlock } else { "" });
                &html
            }
            #[cfg(feature = "browser-session")]
            (true, "text/javascript") if workspace => concat!(
                include_str!("owner.js"),
                "\n",
                include_str!("unlock.js"),
                "\n",
                include_str!("work.js"),
                "\n",
                include_str!("workspace.js")
            ),
            #[cfg(feature = "browser-session")]
            (true, "text/css") if workspace => concat!(
                include_str!("owner.css"),
                "\n",
                include_str!("workspace.css")
            ),
            #[cfg(feature = "offline-chat")]
            (true, "text/javascript") => {
                concat!(
                    include_str!("owner.js"),
                    "\n",
                    include_str!("unlock.js"),
                    "\n",
                    include_str!("chat.js")
                )
            }
            #[cfg(feature = "offline-chat")]
            (true, "text/css") => {
                concat!(include_str!("owner.css"), "\n", include_str!("chat.css"))
            }
            _ => data,
        };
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
