use glide_ipc::keychain::TwoFactorMethod;

use super::{Prompt, Server, Wizard};

fn filled() -> Wizard {
    Wizard {
        email: " artem@example.com ".into(),
        password: "pw".into(),
        method: Some(TwoFactorMethod::Authenticator),
        code: "123456".into(),
        ..Wizard::default()
    }
}

#[test]
fn a_two_step_code_goes_with_its_method() {
    let login = filled().login();
    assert_eq!(login.email, "artem@example.com");
    assert_eq!(
        login.two_factor.map(|two| (two.method, two.code)),
        Some((TwoFactorMethod::Authenticator, "123456".into()))
    );
    assert_eq!(login.device_code, None);
}

#[test]
fn a_device_code_is_sent_as_one_and_not_as_a_two_step_code() {
    let login = Wizard { prompt: Prompt::Device, ..filled() }.login();
    assert_eq!(login.device_code.as_deref(), Some("123456"));
    assert!(login.two_factor.is_none());
}

#[test]
fn an_own_server_needs_https_unless_it_is_this_machine() {
    let mut wizard = Wizard { server: Server::Own, url: "http://vault.lan".into(), code: String::new(), ..filled() };
    assert!(!wizard.can_sign_in());
    wizard.url = "https://vault.lan/".into();
    assert!(wizard.can_sign_in());
    assert_eq!(wizard.server_url(), "https://vault.lan");
}
