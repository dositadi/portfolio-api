use domain::admin::{
    Contact, ContactError, Email, EmailError, Password, PasswordError, Person, PersonError,
};

#[derive(Debug, Clone)]
pub struct NewAdmin {
    pub first_name: Person,
    pub last_name: Person,
    pub password: Password,
    pub email: Email,
    pub phone: Contact,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum AdminError {
    #[error("inavalid name: {0}")]
    PersonError(#[from] PersonError),
    #[error("invalid password: {0}")]
    PasswordError(#[from] PasswordError),
    #[error("invalid email: {0}")]
    EmailError(#[from] EmailError),
    #[error("invalid contact: {0}")]
    ContactError(#[from] ContactError),
}

impl NewAdmin {
    #[must_use]
    pub fn new(
        first_name: &str,
        last_name: &str,
        password: &str,
        email: &str,
        phone: &str,
    ) -> Result<Self, AdminError> {
        let first_name = Person::parse(first_name)?;
        let last_name = Person::parse(last_name)?;
        let email = Email::parse(email)?;

        Ok(Self {
            first_name: first_name.clone(),
            last_name: last_name.clone(),
            email: email.clone(),
            password: Password::parse(password, first_name, last_name, email)?,
            phone: Contact::parse(phone)?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Admin {
    pub id: uuid::Uuid,
    pub first_name: String,
    pub last_name: String,
    pub password: String,
    pub email: String,
    pub phone: String,
    pub created_at: time::OffsetDateTime,
}

pub trait AdminRepository: Send + Sync {
    fn get_by_id(id: uuid::Uuid) -> impl Future<Output = Admin> + Send;
    fn get_by_email(email: &str) -> impl Future<Output = Admin> + Send;
}
