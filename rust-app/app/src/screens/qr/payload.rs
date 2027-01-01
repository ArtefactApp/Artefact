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
            Kind::Link => crate::i18n::tr("qr_link"),
            Kind::Wifi => "Wi-Fi network",
            Kind::Contact => crate::i18n::tr("qr_contact"),
            Kind::Email => crate::i18n::tr("qr_email"),
            Kind::Phone => "Phone number",
            Kind::Sms => crate::i18n::tr("qr_message"),
            Kind::Location => crate::i18n::tr("qr_location"),
            Kind::Event => "Event",
            Kind::Text => crate::i18n::tr("photo_text"),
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

/// A kind of code the QR screen makes, with the fields it asks for (the
/// Kotlin app's `QrType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Make {
    Link,
    Text,
    Contact,
    Wifi,
    Email,
    Phone,
    Sms,
    Location,
    Event,
}

impl Make {
    pub const ALL: [Make; 9] = [
        Make::Link,
        Make::Text,
        Make::Contact,
        Make::Wifi,
        Make::Email,
        Make::Phone,
        Make::Sms,
        Make::Location,
        Make::Event,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Make::Link => crate::i18n::tr("qr_link"),
            Make::Text => crate::i18n::tr("photo_text"),
            Make::Contact => crate::i18n::tr("qr_contact"),
            Make::Wifi => crate::i18n::tr("qr_wifi"),
            Make::Email => crate::i18n::tr("qr_email"),
            Make::Phone => crate::i18n::tr("qr_phone"),
            Make::Sms => crate::i18n::tr("qr_sms"),
            Make::Location => crate::i18n::tr("qr_location"),
            Make::Event => "Event",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Make::Link => Icon::Link,
            Make::Text => Icon::Copy,
            Make::Contact => Icon::User,
            Make::Wifi => Icon::Wifi,
            Make::Email => Icon::Mail,
            Make::Phone | Make::Sms => Icon::Phone,
            Make::Location => Icon::Info,
            Make::Event => Icon::Calendar,
        }
    }

    /// The names of its fields, in order.
    pub fn fields(self) -> &'static [&'static str] {
        match self {
            Make::Link => &["Web address"],
            Make::Text => const { &[crate::i18n::tk("qr_message")] },
            Make::Contact => {
                const { &[crate::i18n::tk("common_your_name"), crate::i18n::tk("my_qr_phone"), crate::i18n::tk("sign_section_email"), crate::i18n::tk("my_qr_link")] }
            }
            Make::Wifi => const { &[crate::i18n::tk("qr_network"), crate::i18n::tk("common_password")] },
            Make::Email => const { &["Email address", crate::i18n::tk("qr_subject")] },
            Make::Phone => &["Phone number"],
            Make::Sms => &["Phone number", "Message (optional)"],
            Make::Location => const { &[crate::i18n::tk("qr_lat"), crate::i18n::tk("qr_lon")] },
            Make::Event => {
                const { &[crate::i18n::tk("qr_event_name"), "Starts (2026-12-31 18:00)", "Ends (2026-12-31 19:00)", "Place (optional)"] }
            }
        }
    }

    /// The text the code holds for these field values, or what is wrong with
    /// them. `security` is a Wi-Fi network's: "WPA", "WEP" or "nopass".
    pub fn encode(self, values: &[String], security: &str) -> Result<String, &'static str> {
        let v = |i: usize| values.get(i).map_or("", String::as_str);
        let first = v(0).trim();
        if first.is_empty() && self != Make::Text {
            return Err("Fill in the first field.");
        }
        let phone = |s: &str| -> Result<String, &'static str> {
            let p: String = s.trim().chars().filter(|c| !" ()-".contains(*c)).collect();
            let digits = p.strip_prefix('+').unwrap_or(&p);
            if (2..=15).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit()) {
                Ok(p)
            } else {
                Err("That phone number doesn\u{2019}t look right.")
            }
        };
        match self {
            Make::Link => web_link(first).ok_or("Use a web address that starts with http or https."),
            Make::Text => {
                if v(0).is_empty() {
                    Err("Write the message first.")
                } else {
                    Ok(v(0).to_string())
                }
            }
            Make::Contact => Ok(vcard(&Contact {
                name: first.to_string(),
                phone: v(1).trim().to_string(),
                email: v(2).trim().to_string(),
                link: v(3).trim().to_string(),
            })),
            Make::Wifi => {
                if !["WPA", "WEP", "nopass"].contains(&security) || (security != "nopass" && v(1).is_empty())
                {
                    return Err("A network with a password needs the password.");
                }
                let esc = |s: &str| {
                    s.chars().fold(String::new(), |mut o, c| {
                        if "\\\":;,".contains(c) {
                            o.push('\\');
                        }
                        o.push(c);
                        o
                    })
                };
                let pass = if security == "nopass" { String::new() } else { format!("P:{};", esc(v(1))) };
                Ok(format!("WIFI:T:{security};S:{};{pass};", esc(first)))
            }
            Make::Email => {
                let ok = first.split_once('@').is_some_and(|(a, b)| {
                    !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.')
                }) && !first.contains(char::is_whitespace);
                if !ok {
                    return Err("That email address doesn\u{2019}t look right.");
                }
                let subject = v(1).trim();
                Ok(format!(
                    "mailto:{first}{}",
                    if subject.is_empty() { String::new() } else { format!("?subject={}", percent(subject)) }
                ))
            }
            Make::Phone => Ok(format!("tel:{}", phone(first)?)),
            Make::Sms => {
                let body = v(1);
                Ok(format!(
                    "sms:{}{}",
                    phone(first)?,
                    if body.is_empty() { String::new() } else { format!("?body={}", percent(body)) }
                ))
            }
            Make::Location => {
                let lat: f64 = first.parse().map_err(|_| "Latitude is a number from -90 to 90.")?;
                let lon: f64 = v(1).trim().parse().map_err(|_| "Longitude is a number from -180 to 180.")?;
                if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                    return Err("That place is off the map.");
                }
                Ok(format!("geo:{lat},{lon}"))
            }
            Make::Event => {
                let start = stamp(v(1)).ok_or("Write the start as 2026-12-31 18:00.")?;
                let end = stamp(v(2)).ok_or("Write the end as 2026-12-31 19:00.")?;
                if end <= start {
                    return Err("The event has to end after it starts.");
                }
                let esc = |s: &str| {
                    s.replace('\\', "\\\\").replace(',', "\\,").replace(';', "\\;").replace('\n', "\\n")
                };
                Ok(format!(
                    "BEGIN:VEVENT\r\nSUMMARY:{}\r\nDTSTART:{start}\r\nDTEND:{end}\r\nLOCATION:{}\r\nEND:VEVENT",
                    esc(first),
                    esc(v(3).trim())
                ))
            }
        }
    }
}

/// `2026-12-31 18:00` (or with seconds, or a `T`) as `20261231T180000`.
fn stamp(s: &str) -> Option<String> {
    let s = s.trim().replace('T', " ");
    let (date, time) = s.split_once(' ')?;
    let d: Vec<u32> = date.split('-').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let t: Vec<u32> = time.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (y, mo, day) = (*d.first()?, *d.get(1)?, *d.get(2)?);
    let (h, mi, sec) = (*t.first()?, *t.get(1)?, t.get(2).copied().unwrap_or(0));
    if d.len() != 3 || !(1..=12).contains(&mo) || !(1..=31).contains(&day) || h > 23 || mi > 59 || sec > 59 {
        return None;
    }
    Some(format!("{y:04}{mo:02}{day:02}T{h:02}{mi:02}{sec:02}"))
}

/// `s` as a URL component: everything but letters, digits and `-_.~`.
fn percent(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn each_kind_writes_what_kotlin_writes() {
        assert_eq!(
            Make::Link.encode(&fields(&["https://artefact.app"]), "WPA"),
            Ok("https://artefact.app".into())
        );
        assert!(Make::Link.encode(&fields(&["artefact.app"]), "WPA").is_err());
        assert_eq!(
            Make::Wifi.encode(&fields(&["Home;Net", "pa:ss"]), "WPA"),
            Ok("WIFI:T:WPA;S:Home\\;Net;P:pa\\:ss;;".into())
        );
        assert_eq!(Make::Wifi.encode(&fields(&["Cafe", ""]), "nopass"), Ok("WIFI:T:nopass;S:Cafe;;".into()));
        assert!(Make::Wifi.encode(&fields(&["Cafe", ""]), "WPA").is_err());
        assert_eq!(
            Make::Phone.encode(&fields(&["+91 (984) 50-12345"]), "WPA"),
            Ok("tel:+919845012345".into())
        );
        assert!(Make::Phone.encode(&fields(&["12"]), "WPA").is_ok());
        assert!(Make::Phone.encode(&fields(&["call me"]), "WPA").is_err());
        assert_eq!(
            Make::Sms.encode(&fields(&["12345", "hi there"]), "WPA"),
            Ok("sms:12345?body=hi%20there".into())
        );
        assert_eq!(Make::Location.encode(&fields(&["12.5", "77.25"]), "WPA"), Ok("geo:12.5,77.25".into()));
        assert!(Make::Location.encode(&fields(&["95", "0"]), "WPA").is_err());
        assert_eq!(
            Make::Email.encode(&fields(&["a@b.co", "Hello there"]), "WPA"),
            Ok("mailto:a@b.co?subject=Hello%20there".into())
        );
        assert!(Make::Email.encode(&fields(&["nobody"]), "WPA").is_err());
    }

    #[test]
    fn an_event_needs_dates_in_order() {
        let ok =
            Make::Event.encode(&fields(&["Launch", "2026-12-31 18:00", "2026-12-31 19:30", "Hall"]), "WPA");
        assert_eq!(
            ok,
            Ok("BEGIN:VEVENT\r\nSUMMARY:Launch\r\nDTSTART:20261231T180000\r\nDTEND:20261231T193000\r\nLOCATION:Hall\r\nEND:VEVENT".into())
        );
        assert!(
            Make::Event
                .encode(&fields(&["Launch", "2026-12-31 18:00", "2026-12-31 18:00", ""]), "WPA")
                .is_err()
        );
        assert!(Make::Event.encode(&fields(&["Launch", "tomorrow", "later", ""]), "WPA").is_err());
    }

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
