use regex::Regex;
use secrecy::{ExposeSecret, SecretString};

#[derive(Debug, Clone)]
pub struct Person(String);

const MAX: u32 = 20;
const MIN: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PersonError {
    #[error("invalid name: contains a character hat is not an alphabet")]
    InvalidCharacter,
    #[error("name is too short: min = {MIN}")]
    TooShort,
    #[error("name is too long: max = {MAX}")]
    TooLong,
    #[error("name is empty")]
    Empty,
}

impl Person {
    pub fn parse(name: &str) -> Result<Self, PersonError> {
        match () {
            _ if name.is_empty() => Err(PersonError::Empty)?,
            _ if name
                .chars()
                .into_iter()
                .any(|char| !char.is_ascii_alphabetic()) =>
            {
                Err(PersonError::InvalidCharacter)?
            }
            _ if name.len().lt(&(MIN as usize)) => Err(PersonError::TooShort)?,
            _ if name.len().gt(&(MAX as usize)) => Err(PersonError::TooLong)?,
            _ => Ok(Self(name.to_owned())),
        }
    }

    pub fn to_str(self) -> String {
        self.0
    }  
}

const PHONE_LENGTH: u8 = 11;
#[derive(Debug, Clone)]
pub struct Contact(pub SecretString);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContactError {
    #[error("invalid phone")]
    InvalidPhone,
}

impl Contact {
    pub fn parse(phone: &str) -> Result<Contact, ContactError> {
        if phone.len().lt(&(PHONE_LENGTH as usize))
            || phone.chars().any(|char| !char.is_ascii_digit())
        {
            return Err(ContactError::InvalidPhone);
        }

        let format = |phone: &str| format!("+234{phone}");

        Ok(Contact(SecretString::new(format(phone).into())))
    }
}

const PASSWORD_MAX: usize = 20;
const PASSWORD_MIN: usize = 8;

#[derive(Debug, Clone)]
pub struct Password(pub SecretString);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PasswordError {
    #[error("too long: max = {PASSWORD_MAX}")]
    TooLong,
    #[error("too short: min = {PASSWORD_MIN}")]
    TooShort,
    #[error("password is too easy")]
    Easy,
    #[error("password contains your personnal details")]
    ContainDetails,
}

impl Password {
    pub fn parse(
        password: &str,
        first_name: Person,
        last_name: Person,
        email: Email,
    ) -> Result<Self, PasswordError> {
        let repeating_char = |password: &str| {
            let mut chars = password.chars();

            match chars.next() {
                Some(first) => chars.all(|c| first == c),
                None => true,
            }
        };

        let contains_username = match email
            .0
            .expose_secret()
            .split_once('@')
            .map(|result| password.contains(result.0))
        {
            Some(contained) => {
                if contained {
                    true
                } else {
                    false
                }
            }
            None => false,
        };

        match () {
            _ if password.len().lt(&PASSWORD_MIN) => Err(PasswordError::TooShort),
            _ if password.len().gt(&PASSWORD_MAX) => Err(PasswordError::TooLong),
            _ if password.contains(first_name.0.as_str())
                || password.contains(last_name.0.as_str())
                || contains_username == true =>
            {
                Err(PasswordError::ContainDetails)
            }
            _ if repeating_char(password) => Err(PasswordError::Easy),
            _ => Ok(Self(SecretString::new(password.into()))),
        }
    }
}

const EMAIL_LENGTH: i8 = 30;

#[derive(Debug, Clone)]
pub struct Email(pub SecretString);

#[derive(Debug, Clone, thiserror::Error)]
pub enum EmailError {
    #[error("invalid email")]
    InvalidEmail,
    #[error("the email is too long: max = {EMAIL_LENGTH}")]
    TooLong,
}

impl Email {
    pub fn parse(email: &str) -> Result<Email, EmailError> {
        const EMAIL_REGEX: &str = r#"^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$"#;

        let regex = Regex::new(EMAIL_REGEX).map_err(|_| EmailError::InvalidEmail)?;

        match regex.is_match(email) {
            true => Ok(Email(SecretString::new(email.into()))),
            false => Err(EmailError::InvalidEmail),
        }
    }
}
