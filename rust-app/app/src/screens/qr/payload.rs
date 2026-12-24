//! What a code says: the vCard My QR code holds, and what a scanned text is
//! (a link, a Wi-Fi network, a contact...), so the result can name it and
//! offer what fits.

use rust_glass::prelude::Icon;

use crate::mock::Contact;

/// The vCard of `c`, as the Kotlin app writes it: version 3.0, the name, then
/// the phone, email and link that are filled in.
pub fn vcard(c: &Contact) -> String {
    fn escape(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', "\\n")
            .replace(';', "\\;")
            .replace(',', "\\,")
    }
    let mut lines = vec!["BEGIN:VCARD".to_string(), "VERSION:3.0".to_string()];
    lines.push(format!("N:{};;;;", escape(&c.name)));
    lines.push(format!("FN:{}", escape(&c.name)));
    for (tag, value) in [("TEL", &c.phone), ("EMAIL", &c.email), ("URL", &c.link)] {
        if !value.is_empty() {
            lines.push(format!("{tag}:{}", escape(value)));
        }
    }
    lines.push("END:VCARD".into());
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out
}

/// What a scanned text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Link,
    Wifi,
    Contact,
    Email,
    Phone,
    Sms,
    Location,
    Event,
    Text,
}

impl Kind {
    pub fn of(text: &str) -> Self {
        let t = text.trim();
        let lower = t.to_ascii_lowercase();
        if web_link(t).is_some() {
            Kind::Link
        } else if lower.starts_with("wifi:") {
            Kind::Wifi
        } else if lower.starts_with("begin:vcard") || lower.starts_with("mecard:") {
            Kind::Contact
        } else if lower.starts_with("mailto:") {
            Kind::Email
        } else if lower.starts_with("tel:") {
            Kind::Phone
        } else if lower.starts_with("sms:") || lower.starts_with("smsto:") {
            Kind::Sms
        } else if lower.starts_with("geo:") {
            Kind::Location
        } else if lower.starts_with("begin:vevent") {
            Kind::Event
        } else {
            Kind::Text
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Link => "Link",
            Kind::Wifi => "Wi-Fi network",
            Kind::Contact => "Contact",
            Kind::Email => "Email",
            Kind::Phone => "Phone number",
            Kind::Sms => "Message",
            Kind::Location => "Location",
            Kind::Event => "Event",
            Kind::Text => "Text",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Kind::Link => Icon::Link,
            Kind::Wifi => Icon::Wifi,
            Kind::Contact => Icon::User,
            Kind::Email => Icon::Mail,
            Kind::Phone | Kind::Sms => Icon::Phone,
            Kind::Location => Icon::Info,
            Kind::Event => Icon::Calendar,
            Kind::Text => Icon::Copy,
        }
    }
}

/// The web address in `text`, if the whole text is one: http or https with a
/// host, as Kotlin's `scannedWebLink` accepts.
pub fn web_link(text: &str) -> Option<String> {
    let t = text.trim();
    let (scheme, rest) = t.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    if t.chars().any(char::is_whitespace) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = match host.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h, p),
        _ => (host, ""),
    };
    if host.is_empty() || port.len() > 5 || port.parse::<u32>().is_ok_and(|p| p > 65535) {
        return None;
    }
    Some(t.to_string())
}

/// A short line naming what the text is about, for the result's heading: a
/// link's host, a contact's name, a network's name.
pub fn headline(text: &str) -> String {
    let t = text.trim();
    match Kind::of(t) {
        Kind::Link => {
            let rest = t.split_once("://").map_or(t, |(_, r)| r);
            let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
            host.rsplit_once('@').map_or(host, |(_, h)| h).trim_start_matches("www.").to_string()
        }
        Kind::Contact => t
            .lines()
            .find_map(|l| l.strip_prefix("FN:"))
            .map(|n| n.replace("\\,", ",").replace("\\;", ";"))
            .unwrap_or_else(|| Kind::Contact.label().into()),
        Kind::Wifi => t
            .split(';')
            .find_map(|p| p.strip_prefix("WIFI:S:").or_else(|| p.strip_prefix("S:")))
            .map(str::to_string)
            .unwrap_or_else(|| Kind::Wifi.label().into()),
        k => k.label().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vcard_is_what_kotlin_writes() {
        let c = Contact {
            name: "Asha; Rao".into(),
            phone: "+91 98450 12345".into(),
            email: String::new(),
            link: "https://asha.example".into(),
        };
        assert_eq!(
            vcard(&c),
            "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Asha\\; Rao;;;;\r\nFN:Asha\\; Rao\r\nTEL:+91 98450 12345\r\nURL:https://asha.example\r\nEND:VCARD\r\n"
        );
    }

    #[test]
    fn a_scanned_text_is_named() {
        assert_eq!(Kind::of("https://artefact.app/x"), Kind::Link);
        assert_eq!(Kind::of("WIFI:T:WPA;S:Home;P:secret;;"), Kind::Wifi);
        assert_eq!(Kind::of(&vcard(&Contact { name: "A".into(), ..Default::default() })), Kind::Contact);
        assert_eq!(Kind::of("mailto:a@b.co"), Kind::Email);
        assert_eq!(Kind::of("hello there"), Kind::Text);
        assert_eq!(Kind::of("ftp://files.example"), Kind::Text);
        assert_eq!(headline("https://www.artefact.app/docs?x=1"), "artefact.app");
        assert_eq!(headline("WIFI:T:WPA;S:Home;P:secret;;"), "Home");
    }

    #[test]
    fn only_a_whole_web_address_is_a_link() {
        assert!(web_link(" https://artefact.app:8443/x ").is_some());
        assert!(web_link("https://").is_none());
        assert!(web_link("https://a.b:99999").is_none());
        assert!(web_link("see https://artefact.app").is_none());
        assert!(web_link("javascript://x").is_none());
    }
}
