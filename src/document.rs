use chrono::NaiveDate;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Travel document
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "snake_case", tag = "type")
)]
pub enum Document {
    /// Passport
    Passport(Passport),
    /// Identity Card
    IdentityCard(IdentityCard),
}

/// Gender
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum Gender {
    /// Male
    Male,
    /// Female
    Female,
    /// Other/unspecified
    Other,
}

/// Passport
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Passport {
    /// Document code, such as P or PP (Doc 9303-4 §4.4)
    pub document_code: String,
    /// Issuing state or organization (ICAO Doc 9303-3 three-letter code)
    pub country: String,
    /// Surname
    pub surnames: Vec<String>,
    /// Given names
    pub given_names: Vec<String>,
    /// Passport number
    pub passport_number: String,
    /// Nationality (ICAO Doc 9303-3 three-letter code)
    pub nationality: String,
    /// Date of birth
    pub birth_date: NaiveDate,
    /// Gender
    pub gender: Gender,
    /// Date of expiry
    pub expiry_date: NaiveDate,
    /// Optional data in line 2 positions 29-42 (Doc 9303-4 §4.2.2.2).
    pub optional_data: Option<String>,
}

/// Identity Card
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct IdentityCard {
    /// Document code, such as I, C or AR (Doc 9303-5 §4.2.2.1)
    pub document_code: String,
    /// Issuing state or organization (ICAO Doc 9303-3 three-letter code)
    pub country: String,
    /// Surname
    pub surnames: Vec<String>,
    /// Given names
    pub given_names: Vec<String>,
    /// Document number, including any characters beyond the 9th
    /// (Doc 9303-5 §4.2.4)
    pub document_number: String,
    /// Nationality (ICAO Doc 9303-3 three-letter code)
    pub nationality: String,
    /// Date of birth
    pub birth_date: NaiveDate,
    /// Gender
    pub gender: Gender,
    /// Date of expiry
    pub expiry_date: NaiveDate,
    /// Optional data in line 1 positions 16–30 (Doc 9303-5 §4.2.2.1), after the
    /// end of the document number and its check digit if the number is longer
    /// than 9 characters.
    pub optional_data_1: Option<String>,
    /// Optional data in line 2 positions 19–29 (Doc 9303-5 §4.2.2.2).
    pub optional_data_2: Option<String>,
}
