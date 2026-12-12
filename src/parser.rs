use crate::document::*;
use crate::error::Error;
use chrono::prelude::*;
use lazy_static::lazy_static;
use regex::Regex;
use std::str;
use std::str::FromStr;

lazy_static! {
    static ref VALID_PASSPORT_MRZ: Regex = Regex::new(r"^[A-Z0-9<]{88}$").unwrap();
    static ref VALID_IDENTITY_CARD_MRZ: Regex = Regex::new(r"^[A-Z0-9<]{90}$").unwrap();
}

const DATE_FORMAT: &str = "%y%m%d";

// Field specification from https://www.icao.int/publications/Documents/9303_p4_cons_en.pdf
// and
// Field specification from https://www.icao.int/publications/Documents/9303_p5_cons_en.pdf
pub(crate) fn parse(data: &str, check: bool) -> Result<Document, Error> {
    // Accept the MRZ either as one string or as its lines separated by line
    // breaks, ignoring whitespace around each line.
    let data: String = data.lines().map(str::trim).collect();
    let data = data.as_str();

    if VALID_PASSPORT_MRZ.is_match(data) {
        parse_passport(data, check)
    } else if VALID_IDENTITY_CARD_MRZ.is_match(data) {
        parse_identity_card(data, check)
    } else {
        Err(Error::InvalidFormat)
    }
}

fn char_to_num(full_str: &str, ind: usize) -> Result<u32, Error> {
    let c = full_str.chars().nth(ind).ok_or(Error::InvalidFormat)?;

    if c.is_ascii_digit() {
        Ok(c.to_digit(10).ok_or(Error::ExpectedDigit)?)
    } else {
        Err(Error::ExpectedDigit)
    }
}

// Check digit calculation from https://www.icao.int/publications/Documents/9303_p3_cons_en.pdf (section 4.9)
fn verify_check_digit(slice: &str, check_digit: u32) -> Result<(), Error> {
    let mut weighting_iter = [7, 3, 1].iter().cycle();

    let mut next = || weighting_iter.next().expect("cycle iter stopped");

    let char_weighting = |c: char| -> Result<u32, Error> {
        let num = match c {
            '0' => 0,
            '1' => 1,
            '2' => 2,
            '3' => 3,
            '4' => 4,
            '5' => 5,
            '6' => 6,
            '7' => 7,
            '8' => 8,
            '9' => 9,
            'A' => 10,
            'B' => 11,
            'C' => 12,
            'D' => 13,
            'E' => 14,
            'F' => 15,
            'G' => 16,
            'H' => 17,
            'I' => 18,
            'J' => 19,
            'K' => 20,
            'L' => 21,
            'M' => 22,
            'N' => 23,
            'O' => 24,
            'P' => 25,
            'Q' => 26,
            'R' => 27,
            'S' => 28,
            'T' => 29,
            'U' => 30,
            'V' => 31,
            'W' => 32,
            'X' => 33,
            'Y' => 34,
            'Z' => 35,
            '<' => 0,
            _ => return Err(Error::InvalidChar),
        };

        Ok(num * next())
    };

    let sum: u32 = slice
        .chars()
        .map(char_weighting)
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .sum();

    let expected_check_digit = sum % 10;

    if check_digit == expected_check_digit {
        Ok(())
    } else {
        Err(Error::BadCheckDigit)
    }
}

// Doc 9303-3 §4.8 gives dates as YYMMDD without saying how to pick the
// century. A date of birth can't be in the future, so if it would be later
// than `today` it belongs to the previous century.
fn parse_birth_date(data: &str, today: NaiveDate) -> Result<NaiveDate, Error> {
    let birth_date =
        NaiveDate::parse_from_str(data, DATE_FORMAT).map_err(|_| Error::InvalidBirthDate)?;

    if birth_date > today {
        birth_date
            .with_year(birth_date.year() - 100)
            .ok_or(Error::InvalidBirthDate)
    } else {
        Ok(birth_date)
    }
}

fn parse_optional_data(data: &str) -> Option<String> {
    let str = data.trim_matches('<');
    if str.is_empty() {
        return None;
    }
    Some(str.into())
}

fn parse_passport(data: &str, check: bool) -> Result<Document, Error> {
    let mrz = data.as_bytes();

    if mrz[0] != b'P' {
        return Err(Error::InvalidDocumentType);
    }

    let document_code = data[0..2].replace('<', "");
    let country = str::from_utf8(&mrz[2..5]).unwrap().replace('<', "");
    let mut names = str::from_utf8(&mrz[5..44])
        .unwrap()
        .split("<<")
        .collect::<Vec<_>>();

    names.reverse();

    let surnames = names
        .pop()
        .ok_or(Error::InvalidFormat)?
        .split('<')
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect::<Vec<_>>();

    let given_names = names
        .pop()
        .ok_or(Error::InvalidFormat)?
        .split('<')
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect::<Vec<_>>();

    let passport_number = str::from_utf8(&mrz[44..53]).unwrap().replace('<', "");
    if check {
        verify_check_digit(&data[44..53], char_to_num(data, 53)?)?;
    }

    let nationality = str::from_utf8(&mrz[54..57]).unwrap().replace('<', "");
    let birth_date = parse_birth_date(&data[57..63], Utc::now().date_naive())?;

    if check {
        verify_check_digit(&data[57..63], char_to_num(data, 63)?)?;
    }

    let gender = match mrz[64] {
        b'M' => Gender::Male,
        b'F' => Gender::Female,
        _ => Gender::Other,
    };

    let expiry_date = NaiveDate::parse_from_str(str::from_utf8(&mrz[65..71]).unwrap(), DATE_FORMAT)
        .map_err(|_| Error::InvalidExpiryDate)?;

    if check {
        verify_check_digit(&data[65..71], char_to_num(data, 71)?)?;

        if !data[72..87].chars().all(|c| c == '<') {
            verify_check_digit(&data[72..86], char_to_num(data, 86)?)?;
        }

        let comp_check_digit_str = format!("{}{}{}", &data[44..54], &data[57..64], &data[65..87]);
        verify_check_digit(&comp_check_digit_str, char_to_num(data, 87)?)?;
    }

    let optional_data = parse_optional_data(&data[72..86]);

    Ok(Document::Passport(Passport {
        document_code,
        country,
        surnames,
        given_names,
        passport_number,
        nationality,
        birth_date,
        gender,
        expiry_date,
        optional_data,
    }))
}

fn parse_identity_card(data: &str, check: bool) -> Result<Document, Error> {
    let mrz = data.as_bytes();

    if (mrz[0] != b'I') && (mrz[0] != b'A') && (mrz[0] != b'C') {
        return Err(Error::InvalidDocumentType);
    }

    let document_code = data[0..2].replace('<', "");
    let country = str::from_utf8(&mrz[2..5]).unwrap().replace('<', "");

    let mut names = str::from_utf8(&mrz[60..])
        .unwrap()
        .split("<<")
        .collect::<Vec<_>>();

    names.reverse();

    let surnames = names
        .pop()
        .ok_or(Error::InvalidFormat)?
        .split('<')
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect::<Vec<_>>();

    let given_names = names
        .pop()
        .ok_or(Error::InvalidFormat)?
        .split('<')
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect::<Vec<_>>();

    // Doc 9303-5 §4.2.2 note j and §4.2.4: a document number longer than 9
    // characters has its first 9 characters in line 1 positions 6-14, a filler
    // in position 15 instead of the check digit, and the rest of the number
    // followed by its check digit and a filler from position 16 on.
    let long_number_len = data[15..30].find('<').unwrap_or(15);
    let (document_number, optional_data_1) = if mrz[14] == b'<' && long_number_len >= 2 {
        // The check digit covers positions 6-14 and 16 to the end of the
        // number, leaving out the filler in position 15.
        let full_number = format!("{}{}", &data[5..14], &data[15..15 + long_number_len - 1]);
        if check {
            verify_check_digit(&full_number, char_to_num(data, 15 + long_number_len - 1)?)?;
        }
        (
            full_number.replace('<', ""),
            parse_optional_data(&data[15 + long_number_len..30]),
        )
    } else {
        if check {
            verify_check_digit(&data[5..14], char_to_num(data, 14)?)?;
        }
        (
            data[5..14].replace('<', ""),
            parse_optional_data(&data[15..30]),
        )
    };

    let nationality = str::from_utf8(&mrz[45..48]).unwrap().replace('<', "");
    let birth_date = parse_birth_date(&data[30..36], Utc::now().date_naive())?;

    if check {
        verify_check_digit(&data[30..36], char_to_num(data, 36)?)?;
    }

    let gender = match mrz[37] {
        b'M' => Gender::Male,
        b'F' => Gender::Female,
        _ => Gender::Other,
    };

    let expiry_date = NaiveDate::parse_from_str(str::from_utf8(&mrz[38..44]).unwrap(), DATE_FORMAT)
        .map_err(|_| Error::InvalidExpiryDate)?;

    if check {
        verify_check_digit(&data[38..44], char_to_num(data, 44)?)?;

        let comp_check_digit_str = format!(
            "{}{}{}{}",
            &data[5..30],
            &data[30..37],
            &data[38..45],
            &data[48..59]
        );
        verify_check_digit(&comp_check_digit_str, char_to_num(data, 59)?)?;
    }

    let optional_data_2 = parse_optional_data(&data[48..59]);

    Ok(Document::IdentityCard(IdentityCard {
        document_code,
        country,
        surnames,
        given_names,
        document_number,
        nationality,
        birth_date,
        gender,
        expiry_date,
        optional_data_1,
        optional_data_2,
    }))
}

impl FromStr for Document {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse(s, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_passport_with_fillers() {
        let mrz = "P<CANMARTIN<<SARAH<<<<<<<<<<<<<<<<<<<<<<<<<<\
                   ZE000509<9CAN8501019F2301147<<<<<<<<<<<<<<<8";
        match parse(mrz, true).unwrap() {
            Document::Passport(passport) => {
                assert_eq!(passport.country, "CAN");
                assert_eq!(passport.surnames, vec!["MARTIN"]);
                assert_eq!(passport.given_names, vec!["SARAH"]);
                assert_eq!(passport.passport_number, "ZE000509");
                assert_eq!(passport.nationality, "CAN");
                assert_eq!(passport.optional_data, None);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_passport() {
        let mrz = "P<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\
                   L898902C36UTO7408122F1204159ZE184226B<<<<<10";
        match parse(mrz, true).unwrap() {
            Document::Passport(passport) => {
                assert_eq!(passport.document_code, "P");
                assert_eq!(passport.country, "UTO");
                assert_eq!(passport.surnames, vec!["ERIKSSON"]);
                assert_eq!(passport.given_names, vec!["ANNA", "MARIA"]);
                assert_eq!(passport.passport_number, "L898902C3");
                assert_eq!(passport.nationality, "UTO");
                assert_eq!(passport.birth_date.year(), 1974);
                assert_eq!(passport.birth_date.month(), 8);
                assert_eq!(passport.birth_date.day(), 12);
                assert_eq!(passport.gender, Gender::Female);
                assert_eq!(passport.expiry_date.year(), 2012);
                assert_eq!(passport.expiry_date.month(), 4);
                assert_eq!(passport.expiry_date.day(), 15);
                assert_eq!(passport.optional_data, Some("ZE184226B".into()));
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_passport_multiple_names() {
        let mrz = "P<UTOERIKSSON<JOHNSON<<ANNA<MARIA<<<<<<<<<<<\
                   L898902C36UTO7408122F1204159ZE184226B<<<<<10";
        match parse(mrz, true).unwrap() {
            Document::Passport(passport) => {
                assert_eq!(passport.country, "UTO");
                assert_eq!(passport.surnames, vec!["ERIKSSON", "JOHNSON"]);
                assert_eq!(passport.given_names, vec!["ANNA", "MARIA"]);
                assert_eq!(passport.passport_number, "L898902C3");
                assert_eq!(passport.nationality, "UTO");
                assert_eq!(passport.birth_date.year(), 1974);
                assert_eq!(passport.birth_date.month(), 8);
                assert_eq!(passport.birth_date.day(), 12);
                assert_eq!(passport.gender, Gender::Female);
                assert_eq!(passport.expiry_date.year(), 2012);
                assert_eq!(passport.expiry_date.month(), 4);
                assert_eq!(passport.expiry_date.day(), 15);
                assert_eq!(passport.optional_data, Some("ZE184226B".into()));
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_passport_with_optional_data() {
        let mrz = "P<GBRBLUNDBY<<MICHAEL<<<<<<<<<<<<<<<<<<<<<<<\
            4133285200GBR4904243M1601013<A<<B<<<C<<<<<52";
        match parse(mrz, true).unwrap() {
            Document::Passport(passport) => {
                assert_eq!(passport.country, "GBR");
                assert_eq!(passport.surnames, vec!["BLUNDBY"]);
                assert_eq!(passport.given_names, vec!["MICHAEL"]);
                assert_eq!(passport.passport_number, "413328520");
                assert_eq!(passport.nationality, "GBR");
                assert_eq!(passport.birth_date.year(), 1949);
                assert_eq!(passport.birth_date.month(), 4);
                assert_eq!(passport.birth_date.day(), 24);
                assert_eq!(passport.gender, Gender::Male);
                assert_eq!(passport.expiry_date.year(), 2016);
                assert_eq!(passport.expiry_date.month(), 1);
                assert_eq!(passport.expiry_date.day(), 1);
                assert_eq!(passport.optional_data, Some("A<<B<<<C".into()));
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_passport_truncated_name_keeps_last_character() {
        let mrz = "PPUTONILAVADHANANANDA<<CHAYAPA<DEJTHAMRONG<K\
                   L898902C36UTO7408122F3404159ZE184226B<<<<<16";
        match parse(mrz, true).unwrap() {
            Document::Passport(passport) => {
                assert_eq!(passport.document_code, "PP");
                assert_eq!(passport.surnames, vec!["NILAVADHANANANDA"]);
                assert_eq!(passport.given_names, vec!["CHAYAPA", "DEJTHAMRONG", "K"]);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_passport_with_line_breaks() {
        let mrz = "PPUTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\n\
                   L898902C36UTO7408122F3404159ZE184226B<<<<<16\n";
        match parse(mrz, true).unwrap() {
            Document::Passport(passport) => {
                assert_eq!(passport.passport_number, "L898902C3");
                assert_eq!(passport.surnames, vec!["ERIKSSON"]);
                assert_eq!(passport.given_names, vec!["ANNA", "MARIA"]);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_passport_invalid_length() {
        let mrz = "ABC<<";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidFormat);
    }

    #[test]
    fn parse_passport_invalid_encoding() {
        let mrz = "🕶️";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidFormat);
    }

    #[test]
    fn parse_passport_invalid_document_type() {
        let mrz = "X<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\
                   L898902C36UTO7408122F1204159ZE184226B<<<<<10";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidDocumentType);
    }

    #[test]
    fn parse_passport_invalid_birth_date() {
        let mrz = "P<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\
                   L898902C36UTO7A08122F1204159ZE184226B<<<<<10";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidBirthDate);
    }

    #[test]
    fn parse_birth_date_never_in_the_future() {
        let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let day_before = date(2034, 7, 11);
        let same_day = date(2034, 7, 12);

        assert_eq!(
            parse_birth_date("340712", day_before),
            Ok(date(1934, 7, 12))
        );
        assert_eq!(parse_birth_date("340712", same_day), Ok(date(2034, 7, 12)));
        assert_eq!(
            parse_birth_date("580225", day_before),
            Ok(date(1958, 2, 25))
        );
        assert_eq!(
            parse_birth_date("740812", day_before),
            Ok(date(1974, 8, 12))
        );
        assert_eq!(
            parse_birth_date("7A0812", day_before),
            Err(Error::InvalidBirthDate)
        );
    }

    #[test]
    fn parse_passport_invalid_expiry_date() {
        let mrz = "P<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\
                   L898902C36UTO7408122F1<0A159ZE184226B<<<<<10";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidExpiryDate);
    }

    #[test]
    fn parse_passport_invalid_check_digit() {
        let mrz = "P<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\
                   L898902C36UTO7408122F1204159ZE184226B<<<<<11";
        parse(mrz, false).unwrap();
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::BadCheckDigit);
    }

    #[test]
    fn parse_from_str() {
        let valid_mrz = "P<UTOERIKSSON<<ANNA<MARIA<<<<<<<<<<<<<<<<<<<\
                   L898902C36UTO7408122F1204159ZE184226B<<<<<10";
        valid_mrz.parse::<Document>().unwrap();
        let invalid_mrz = "<";
        invalid_mrz.parse::<Document>().unwrap_err();
    }

    #[test]
    fn parse_identity_card() {
        let mrz = "C<ITACA00000AA4<<<<<<<<<<<<<<<\
        6412308F2212304ITA<<<<<<<<<<<0\
        ROSSI<<BIANCA<<<<<<<<<<<<<<<<<";

        match parse(mrz, true).unwrap() {
            Document::IdentityCard(identity_card) => {
                assert_eq!(identity_card.document_code, "C");
                assert_eq!(identity_card.country, "ITA");
                assert_eq!(identity_card.surnames, vec!["ROSSI"]);
                assert_eq!(identity_card.given_names, vec!["BIANCA"]);
                assert_eq!(identity_card.document_number, "CA00000AA");
                assert_eq!(identity_card.nationality, "ITA");
                assert_eq!(identity_card.birth_date.year(), 1964);
                assert_eq!(identity_card.birth_date.month(), 12);
                assert_eq!(identity_card.birth_date.day(), 30);
                assert_eq!(identity_card.gender, Gender::Female);
                assert_eq!(identity_card.expiry_date.year(), 2022);
                assert_eq!(identity_card.expiry_date.month(), 12);
                assert_eq!(identity_card.expiry_date.day(), 30);
                assert_eq!(identity_card.optional_data_1, None);
                assert_eq!(identity_card.optional_data_2, None);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_identity_card_multiple_names() {
        let mrz = "I<NLDSPECI20212<<<<<<<<<<<<<<<\
        6503101F3108022NLD<<<<<<<<<<<8\
        DE<BRUIJN<<WILLEKE<LISELOTTE<<";

        match parse(mrz, true).unwrap() {
            Document::IdentityCard(identity_card) => {
                assert_eq!(identity_card.country, "NLD");
                assert_eq!(identity_card.surnames, vec!["DE", "BRUIJN"]);
                assert_eq!(identity_card.given_names, vec!["WILLEKE", "LISELOTTE"]);
                assert_eq!(identity_card.document_number, "SPECI2021");
                assert_eq!(identity_card.nationality, "NLD");
                assert_eq!(identity_card.birth_date.year(), 1965);
                assert_eq!(identity_card.birth_date.month(), 3);
                assert_eq!(identity_card.birth_date.day(), 10);
                assert_eq!(identity_card.gender, Gender::Female);
                assert_eq!(identity_card.expiry_date.year(), 2031);
                assert_eq!(identity_card.expiry_date.month(), 8);
                assert_eq!(identity_card.expiry_date.day(), 2);
                assert_eq!(identity_card.optional_data_1, None);
                assert_eq!(identity_card.optional_data_2, None);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_identity_card_nationality_differs_from_issuing_state() {
        // Residence permit (document code AR) issued by one state to a
        // national of another: the nationality (line 2, positions 16-18)
        // differs from the issuing state (line 1, positions 3-5).
        let mrz = "ARD<<Y012345676<<<<<<<<<<<<<<<\
        8503150M3106305TUR<<<<<<<<<<<4\
        YILMAZ<<AHMET<<<<<<<<<<<<<<<<<";

        match parse(mrz, true).unwrap() {
            Document::IdentityCard(identity_card) => {
                assert_eq!(identity_card.document_code, "AR");
                assert_eq!(identity_card.country, "D");
                assert_eq!(identity_card.nationality, "TUR");
                assert_eq!(identity_card.document_number, "Y01234567");
                assert_eq!(identity_card.surnames, vec!["YILMAZ"]);
                assert_eq!(identity_card.given_names, vec!["AHMET"]);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_identity_card_with_optional_data() {
        let mrz = "I<BRAPWVFR5GHV7<<A<<<B<<<C<<<<\
            8610164F3010242BRAOPTIONAL2<<5\
            KYBF<<QZCU<<<<<<<<<<<<<<<<<<<<";
        match parse(mrz, true).unwrap() {
            Document::IdentityCard(identity_card) => {
                assert_eq!(identity_card.country, "BRA");
                assert_eq!(identity_card.surnames, vec!["KYBF"]);
                assert_eq!(identity_card.given_names, vec!["QZCU"]);
                assert_eq!(identity_card.document_number, "PWVFR5GHV");
                assert_eq!(identity_card.nationality, "BRA");
                assert_eq!(
                    identity_card.birth_date,
                    NaiveDate::parse_from_str("861016", DATE_FORMAT).unwrap()
                );
                assert_eq!(identity_card.gender, Gender::Female);
                assert_eq!(
                    identity_card.expiry_date,
                    NaiveDate::parse_from_str("301024", DATE_FORMAT).unwrap()
                );
                assert_eq!(identity_card.optional_data_1, Some("A<<<B<<<C".into()));
                assert_eq!(identity_card.optional_data_2, Some("OPTIONAL2".into()));
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_identity_card_long_document_number() {
        let mrz = "I<UTOD23145890<AB33<<<<<<<<<<<\
        7408122F1204159UTO<<<<<<<<<<<8\
        ERIKSSON<<ANNA<MARIA<<<<<<<<<<";

        for check in [true, false] {
            match parse(mrz, check).unwrap() {
                Document::IdentityCard(identity_card) => {
                    assert_eq!(identity_card.document_code, "I");
                    assert_eq!(identity_card.country, "UTO");
                    assert_eq!(identity_card.document_number, "D23145890AB3");
                    assert_eq!(identity_card.optional_data_1, None);
                    assert_eq!(identity_card.optional_data_2, None);
                    assert_eq!(identity_card.surnames, vec!["ERIKSSON"]);
                    assert_eq!(identity_card.given_names, vec!["ANNA", "MARIA"]);
                    assert_eq!(
                        identity_card.birth_date,
                        NaiveDate::from_ymd_opt(1974, 8, 12).unwrap()
                    );
                }
                _ => panic!("unexpected document"),
            }
        }
    }

    #[test]
    fn parse_identity_card_long_document_number_with_optional_data() {
        let mrz = "I<UTOD23145890<AB33<A<<<B<<<C<\
        7408122F1204159UTO<<<<<<<<<<<3\
        ERIKSSON<<ANNA<MARIA<<<<<<<<<<";

        match parse(mrz, true).unwrap() {
            Document::IdentityCard(identity_card) => {
                assert_eq!(identity_card.document_number, "D23145890AB3");
                assert_eq!(identity_card.optional_data_1, Some("A<<<B<<<C".into()));
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_identity_card_long_document_number_bad_check_digit() {
        // The document number check digit should be 3, not 7.
        let mrz = "I<UTOD23145890<AB37<<<<<<<<<<<\
        7408122F1204159UTO<<<<<<<<<<<0\
        ERIKSSON<<ANNA<MARIA<<<<<<<<<<";

        parse(mrz, false).unwrap();
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::BadCheckDigit);
    }

    #[test]
    fn parse_identity_card_with_crlf_and_surrounding_whitespace() {
        let mrz = "  I<UTOD231458907<<<<<<<<<<<<<<<\r\n\
                   7408122F1204159UTO<<<<<<<<<<<6 \r\n\
                   ERIKSSON<<ANNA<MARIA<<<<<<<<<<\r\n";
        match parse(mrz, true).unwrap() {
            Document::IdentityCard(identity_card) => {
                assert_eq!(identity_card.document_number, "D23145890");
                assert_eq!(identity_card.surnames, vec!["ERIKSSON"]);
                assert_eq!(identity_card.given_names, vec!["ANNA", "MARIA"]);
            }
            _ => panic!("unexpected document"),
        }
    }

    #[test]
    fn parse_identity_card_invalid_length() {
        let mrz = "I<<<";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidFormat);
    }

    #[test]
    fn parse_identity_card_invalid_encoding() {
        let mrz = "👺";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidFormat);
    }

    #[test]
    fn parse_identity_card_invalid_document_type() {
        let mrz = "Z<NLDSPECI20212<<<<<<<<<<<<<<<\
        6503101F3108022NLD<<<<<<<<<<<8\
        DE<BRUIJN<<WILLEKE<LISELOTTE<<";
        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidDocumentType);
    }

    #[test]
    fn parse_identity_card_invalid_birth_date() {
        let mrz = "I<NLDSPECI20212<<<<<<<<<<<<<<<\
        6K03101F3108022NLD<<<<<<<<<<<8\
        DE<BRUIJN<<WILLEKE<LISELOTTE<<";

        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidBirthDate);
    }

    #[test]
    fn parse_identity_card_invalid_expiry_date() {
        let mrz = "I<NLDSPECI20212<<<<<<<<<<<<<<<\
        6503101F31080W2NLD<<<<<<<<<<<8\
        DE<BRUIJN<<WILLEKE<LISELOTTE<<";

        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::InvalidExpiryDate);
    }

    #[test]
    fn parse_identity_card_invalid_check_digit() {
        let mrz = "I<NLDSPECI20212<<<<<<<<<<<<<<<\
        6503101F3108022NLD<<<<<<<<<<<9\
        DE<BRUIJN<<WILLEKE<LISELOTTE<<";

        let error = parse(mrz, true).unwrap_err();
        assert_eq!(error, Error::BadCheckDigit);
    }
}
