use mdictlib::Error as MdictError;

pub fn format_mdict_error(error: MdictError) -> String {
    match error {
        MdictError::MissingPasscode | MdictError::InvalidPasscode(_) => {
            "This dictionary needs a passcode, which is not supported yet.".to_string()
        }
        other => other.to_string(),
    }
}
