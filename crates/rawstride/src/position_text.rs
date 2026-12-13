#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CoordinateError {
    DecimalComma,
    NotTwo,
    NotReadable,
    LatitudeRange,
    LongitudeRange,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AltitudeError {
    DecimalComma,
    NotReadable,
    Range,
}

pub(crate) fn parse_coordinates(text: &str) -> Result<Option<(String, String)>, CoordinateError> {
    let text = text
        .replace('−', "-")
        .replace('º', "°")
        .replace(['′', '’'], "'")
        .replace(['″', '”'], "\"")
        .replace("''", "\"")
        .replace('\u{a0}', " ");
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if !text.contains('.')
        && text.as_bytes().windows(3).any(|window| {
            matches!(window, [first, b',', last] if first.is_ascii_digit() && last.is_ascii_digit())
        })
    {
        return Err(CoordinateError::DecimalComma);
    }

    let (latitude, longitude) = if text.contains([',', ';']) {
        pair(text.split([',', ';']))?
    } else if let Some((index, _)) = text.char_indices().find(|&(index, ch)| {
        matches!(ch, 'N' | 'n' | 'S' | 's')
            && text
                .get(..index)
                .unwrap_or_default()
                .trim_end()
                .ends_with(|ch: char| ch.is_ascii_digit() || matches!(ch, '°' | '\'' | '"'))
    }) {
        let (latitude, longitude) = text.split_at(index + 1);
        if longitude.trim().is_empty() {
            return Err(CoordinateError::NotTwo);
        }
        (latitude, longitude)
    } else {
        let (latitude, longitude) = pair(text.split_whitespace())?;
        if signed_decimal(latitude).is_none() || signed_decimal(longitude).is_none() {
            return Err(CoordinateError::NotReadable);
        }
        (latitude, longitude)
    };

    Ok(Some((
        coordinate(
            latitude.trim(),
            'N',
            'S',
            90,
            CoordinateError::LatitudeRange,
        )?,
        coordinate(
            longitude.trim(),
            'E',
            'W',
            180,
            CoordinateError::LongitudeRange,
        )?,
    )))
}

fn pair<'a>(
    mut parts: impl Iterator<Item = &'a str>,
) -> Result<(&'a str, &'a str), CoordinateError> {
    match (parts.next(), parts.next(), parts.next()) {
        (Some(first), Some(second), None)
            if !first.trim().is_empty() && !second.trim().is_empty() =>
        {
            Ok((first, second))
        }
        _ => Err(CoordinateError::NotTwo),
    }
}

fn coordinate(
    text: &str,
    positive_letter: char,
    negative_letter: char,
    limit: u32,
    range_error: CoordinateError,
) -> Result<String, CoordinateError> {
    use CoordinateError::NotReadable;

    let (number, letter) =
        if let Some(letter) = text.chars().next().filter(char::is_ascii_alphabetic) {
            (
                text.strip_prefix(letter).unwrap_or_default().trim_start(),
                Some(letter),
            )
        } else if let Some(letter) = text.chars().last().filter(char::is_ascii_alphabetic) {
            (
                text.strip_suffix(letter).unwrap_or_default().trim_end(),
                Some(letter),
            )
        } else {
            (text, None)
        };
    let (signed_negative, magnitude) = sign_and_magnitude(number);
    let negative = if let Some(letter) = letter {
        let letter = letter.to_ascii_uppercase();
        if number.starts_with(['+', '-'])
            || (letter != positive_letter && letter != negative_letter)
        {
            return Err(NotReadable);
        }
        letter == negative_letter
    } else {
        signed_negative
    };

    let (degrees, remainder) = magnitude
        .split_once('°')
        .map_or((magnitude, ""), |(degrees, rest)| {
            (degrees.trim_end(), rest.trim())
        });
    if !decimal(degrees) {
        return Err(NotReadable);
    }
    if remainder.is_empty() {
        if exceeds(degrees, limit) {
            return Err(range_error);
        }
        return Ok(if negative && !is_zero(degrees) {
            format!("-{degrees}")
        } else if negative {
            "0".to_owned()
        } else {
            degrees.to_owned()
        });
    }

    let (minutes, seconds) = remainder.split_once('\'').ok_or(NotReadable)?;
    let minutes = minutes.trim_end();
    let seconds = seconds.trim();
    let seconds = if seconds.is_empty() {
        "0"
    } else {
        if minutes.contains('.') {
            return Err(NotReadable);
        }
        seconds.strip_suffix('"').ok_or(NotReadable)?.trim_end()
    };
    if degrees.contains('.') || !decimal(minutes) || !decimal(seconds) {
        return Err(NotReadable);
    }
    let degrees_value = degrees.parse::<f64>().map_err(|_| NotReadable)?;
    let minutes_value = minutes.parse::<f64>().map_err(|_| NotReadable)?;
    let seconds_value = seconds.parse::<f64>().map_err(|_| NotReadable)?;
    if whole_part(minutes) >= 60.0 || whole_part(seconds) >= 60.0 {
        return Err(NotReadable);
    }
    if degrees_value > f64::from(limit)
        || (degrees_value == f64::from(limit) && !(is_zero(minutes) && is_zero(seconds)))
    {
        return Err(range_error);
    }
    let value = degrees_value + minutes_value / 60.0 + seconds_value / 3600.0;
    let rounded = (value * 100_000_000.0).round() / 100_000_000.0;
    let magnitude = format!("{rounded:.8}");
    let magnitude = magnitude.trim_end_matches('0').trim_end_matches('.');
    Ok(if negative && rounded != 0.0 {
        format!("-{magnitude}")
    } else {
        magnitude.to_owned()
    })
}

pub(crate) fn parse_altitude(text: &str) -> Result<Option<String>, AltitudeError> {
    let text = text.replace('−', "-");
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.contains(',') {
        return Err(AltitudeError::DecimalComma);
    }
    let number = text.strip_suffix(['m', 'M']).map_or(text, str::trim_end);
    let (_, magnitude) = signed_decimal(number).ok_or(AltitudeError::NotReadable)?;
    if exceeds(magnitude, 100_000) {
        return Err(AltitudeError::Range);
    }
    Ok(Some(number.trim_start_matches('+').to_owned()))
}

fn sign_and_magnitude(text: &str) -> (bool, &str) {
    (
        text.starts_with('-'),
        text.strip_prefix(['-', '+']).unwrap_or(text),
    )
}

fn signed_decimal(text: &str) -> Option<(bool, &str)> {
    let (negative, magnitude) = sign_and_magnitude(text);
    decimal(magnitude).then_some((negative, magnitude))
}

fn decimal(text: &str) -> bool {
    fn digits(text: &str) -> bool {
        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
    }

    match text.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(text),
    }
}

fn is_zero(magnitude: &str) -> bool {
    magnitude.bytes().all(|byte| matches!(byte, b'0' | b'.'))
}

fn whole_part(magnitude: &str) -> f64 {
    let whole = magnitude
        .split_once('.')
        .map_or(magnitude, |(whole, _)| whole);
    whole.parse().unwrap_or(f64::INFINITY)
}

fn exceeds(magnitude: &str, limit: u32) -> bool {
    let whole = whole_part(magnitude);
    whole > f64::from(limit)
        || (whole == f64::from(limit)
            && magnitude
                .split_once('.')
                .is_some_and(|(_, fraction)| !is_zero(fraction)))
}

pub(crate) fn coordinates_text(latitude: &str, longitude: &str) -> String {
    match (rounded_decimal(latitude, 6), rounded_decimal(longitude, 6)) {
        (Some(latitude), Some(longitude)) => format!("{latitude}, {longitude}"),
        _ => format!("{latitude}, {longitude}"),
    }
}

pub(crate) fn altitude_text(altitude: &str) -> String {
    rounded_decimal(altitude, 1).unwrap_or_else(|| altitude.to_owned())
}

fn rounded_decimal(text: &str, precision: usize) -> Option<String> {
    let (negative, magnitude) = signed_decimal(text)?;
    let (whole, fraction) = magnitude.split_once('.').unwrap_or((magnitude, ""));
    let whole = whole.trim_start_matches('0');
    let kept = fraction.len().min(precision);
    // Work on decimal digits so a halfway value stays halfway during rounding.
    let mut digits: Vec<_> = b"0"
        .iter()
        .copied()
        .chain(whole.bytes())
        .chain(fraction.bytes().take(kept))
        .collect();
    if fraction
        .as_bytes()
        .get(kept)
        .is_some_and(|&digit| digit >= b'5')
    {
        for digit in digits.iter_mut().rev() {
            if *digit != b'9' {
                *digit += 1;
                break;
            }
            *digit = b'0';
        }
    }
    let digits = String::from_utf8(digits).ok()?;
    let (whole, fraction) = digits.split_at(digits.len() - kept);
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = fraction.trim_end_matches('0');
    let sign = if negative && (whole != "0" || !fraction.is_empty()) {
        "-"
    } else {
        ""
    };
    Some(if fraction.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coordinates(text: &str, latitude: &str, longitude: &str) {
        assert_eq!(
            parse_coordinates(text),
            Ok(Some((latitude.to_owned(), longitude.to_owned()))),
            "{text}"
        );
    }

    #[test]
    fn decimal_coordinates_and_separators() {
        for text in ["59.33,18.07", "59.33, 18.07", "59.33 18.07", "59.33; 18.07"] {
            coordinates(text, "59.33", "18.07");
        }
        coordinates("59, 18", "59", "18");
        coordinates("59 18", "59", "18");
        coordinates("59.329323, -18.0686", "59.329323", "-18.0686");
        coordinates("−59.5, +018.06860", "-59.5", "018.06860");
        coordinates("-00.00, 0.000", "0", "0.000");
        coordinates("-90, 180", "-90", "180");
        assert_eq!(parse_coordinates(" \u{a0} "), Ok(None));
    }

    #[test]
    fn hemisphere_letters_and_degrees_without_minutes() {
        coordinates("59°N 18°E", "59", "18");
        coordinates("59.3293° N, 18.0686° E", "59.3293", "18.0686");
        coordinates("s 59.33, w18.07", "-59.33", "-18.07");
        coordinates("59.33 S, 18.07 e", "-59.33", "18.07");
        coordinates("n59, 18W", "59", "-18");
        coordinates("0S, 0W", "0", "0");
    }

    #[test]
    fn degrees_minutes_and_seconds() {
        coordinates("59°19'45.6\"N 18°4'7.2\"E", "59.32933333", "18.06866667");
        coordinates("59º19′45.6″N, 18°E", "59.32933333", "18");
        coordinates("59° 19.76' N; 18° 4' W", "59.32933333", "-18.06666667");
        coordinates(
            "S59°\u{a0}19’ 45.6'', W18° 4′ 7.2”",
            "-59.32933333",
            "-18.06866667",
        );
        coordinates("90°0'0\"S, 180°0'W", "-90", "-180");
    }

    #[test]
    fn rejects_decimal_commas_before_splitting() {
        for text in ["59,33", "59,33, 18,07", "59,33 18,07", "59,18"] {
            assert_eq!(
                parse_coordinates(text),
                Err(CoordinateError::DecimalComma),
                "{text}"
            );
        }
    }

    #[test]
    fn rejects_bad_coordinate_counts_and_syntax() {
        use CoordinateError::{NotReadable, NotTwo};
        for text in ["59", "59°N", "59, 18, 12", "59 18 12", "text"] {
            assert_eq!(parse_coordinates(text), Err(NotTwo), "{text}");
        }
        for text in [
            "59°61'N, 18°E",
            "18 E, 59 N",
            "-59 N, 18",
            ".5, 1",
            "59., 18",
            "1e1, 18",
            "some text",
            "59.5°19'N, 18°E",
            "59°45.6\"N, 18°E",
            "59°19.5'1\"N, 18°E",
            "59°19'60\"N, 18°E",
            "NN59, 18",
            "N59N, 18",
            "59° 18°",
        ] {
            assert_eq!(parse_coordinates(text), Err(NotReadable), "{text}");
        }
    }

    #[test]
    fn rejects_out_of_range_coordinates_before_rounding() {
        use CoordinateError::{LatitudeRange, LongitudeRange};
        for (text, error) in [
            ("95, 10", LatitudeRange),
            ("10, 190", LongitudeRange),
            ("90°0'1\"N, 10", LatitudeRange),
            ("-90.000000000000000001, 10", LatitudeRange),
            ("10, 180°0.0000000001'W", LongitudeRange),
        ] {
            assert_eq!(parse_coordinates(text), Err(error), "{text}");
        }
    }

    #[test]
    fn altitude_accepts_signed_metres_and_preserves_digits() {
        for (text, expected) in [
            ("-12.5", "-12.5"),
            ("+12.50", "12.50"),
            ("12 m", "12"),
            ("12M", "12"),
            ("−12.5 m", "-12.5"),
            ("-100000", "-100000"),
            ("100000.00", "100000.00"),
        ] {
            assert_eq!(
                parse_altitude(text),
                Ok(Some(expected.to_owned())),
                "{text}"
            );
        }
        assert_eq!(parse_altitude(" \t "), Ok(None));
    }

    #[test]
    fn altitude_rejects_bad_syntax_and_range() {
        use AltitudeError::{DecimalComma, NotReadable, Range};
        for (text, error) in [
            ("12,5", DecimalComma),
            ("1,000", DecimalComma),
            ("100001", Range),
            ("100000.00000000000001", Range),
            ("abc", NotReadable),
            (".5 m", NotReadable),
            ("12 mm", NotReadable),
        ] {
            assert_eq!(parse_altitude(text), Err(error), "{text}");
        }
    }

    #[test]
    fn coordinate_display_rounds_and_preserves_unreadable_pairs() {
        assert_eq!(
            coordinates_text("59.3293234", "18.0685815"),
            "59.329323, 18.068582"
        );
        assert_eq!(
            coordinates_text("-0.0000004", "-18.1234565"),
            "0, -18.123457"
        );
        assert_eq!(coordinates_text("59.9999995", "018.0700000"), "60, 18.07");
        assert_eq!(
            coordinates_text("unknown", "18.0700000"),
            "unknown, 18.0700000"
        );
        assert_eq!(coordinates_text("59.3300000", ""), "59.3300000, ");
    }

    #[test]
    fn altitude_display_rounds_half_away_from_zero() {
        assert_eq!(altitude_text("-12.45"), "-12.5");
        assert_eq!(altitude_text("12.45"), "12.5");
        assert_eq!(altitude_text("12.04"), "12");
        assert_eq!(altitude_text("-0.04"), "0");
        assert_eq!(altitude_text("-0"), "0");
    }

    #[test]
    fn displayed_coordinates_round_trip_within_one_millionth_of_a_degree() {
        for (latitude, longitude) in [
            ("59.32932349", "18.06858151"),
            ("-89.9999999", "179.9999999"),
            ("-0.0000001", "-0.0000005"),
            ("59", "18"),
        ] {
            let display = coordinates_text(latitude, longitude);
            let (lat, lon) = parse_coordinates(&display).unwrap().unwrap();
            for (original, parsed) in [(latitude, lat), (longitude, lon)] {
                let difference = original.parse::<f64>().unwrap() - parsed.parse::<f64>().unwrap();
                assert!(difference.abs() <= 0.000001, "{original}: {display}");
            }
        }
    }
}
