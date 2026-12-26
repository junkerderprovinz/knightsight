//! The windows the panel's page may open: PayPal's wallet logs the donor in through a popup
//! that has to talk back to its opener, so it opens inside the app, and nothing else does.

/// Whether `url` may open as a popup. PayPal's script opens a blank one first and sends it on
/// to PayPal from there.
pub fn allowed(url: &str) -> bool {
    if url == "about:blank" {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let host = authority.split(':').next().unwrap_or_default().to_ascii_lowercase();
    host == "paypal.com" || host.ends_with(".paypal.com")
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn paypal_and_the_blank_page_it_starts_from_may_open() {
        assert!(allowed("about:blank"));
        assert!(allowed("https://www.paypal.com/checkoutnow?token=1"));
        assert!(allowed("https://www.sandbox.paypal.com/"));
        assert!(allowed("https://WWW.PAYPAL.COM"));
    }

    #[test]
    fn every_other_address_stays_shut() {
        for url in [
            "http://www.paypal.com/",
            "https://paypal.com.example.org/",
            "https://evilpaypal.com/",
            "https://www.paypal.com@example.org/",
            "https://example.org/?next=https://www.paypal.com",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!allowed(url), "{url}");
        }
    }
}
