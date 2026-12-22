const LONGEST_LINK: usize = 8 * 1024;
const LONGEST_MAP_URL: usize = 2048;
const SEARCH: &str = "https://www.google.com/maps/search/?api=1";
const DIRECTIONS: &str = "https://www.google.com/maps/dir/?api=1";
const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub(crate) fn web_map(link: &str) -> Option<String> {
    if link.len() > LONGEST_LINK || link.chars().any(char::is_control) {
        return None;
    }
    let url = if let Some(place) = after_scheme(link, "geo:") {
        search(place)?
    } else {
        directions(after_scheme(link, "google.navigation:")?)?
    };
    (url.len() <= LONGEST_MAP_URL).then_some(url)
}

fn after_scheme<'a>(link: &'a str, scheme: &str) -> Option<&'a str> {
    link.get(..scheme.len())
        .filter(|head| head.eq_ignore_ascii_case(scheme))
        .map(|_| &link[scheme.len()..])
}

fn search(place: &str) -> Option<String> {
    let (point, asked) = place.split_once('?').unwrap_or((place, ""));
    let query = param(asked, "q")
        .and_then(|asked| named_place(&asked))
        .or_else(|| point_on_the_map(point))?;
    Some(format!("{SEARCH}&query={}", encoded(&query)))
}

fn directions(route: &str) -> Option<String> {
    let asked = route.trim_start_matches(['/', '?']);
    let destination = param(asked, "q").and_then(|asked| named_place(&asked))?;
    let travel = param(asked, "mode").and_then(|mode| match mode.as_str() {
        "d" => Some("driving"),
        "w" => Some("walking"),
        "b" => Some("bicycling"),
        "l" => Some("two-wheeler"),
        _ => None,
    });
    let avoided = param(asked, "avoid").unwrap_or_default();
    let avoided: Vec<&str> = [('t', "tolls"), ('h', "highways"), ('f', "ferries")]
        .into_iter()
        .filter(|(letter, _)| avoided.contains(*letter))
        .map(|(_, name)| name)
        .collect();
    let mut parts = vec![format!("destination={}", encoded(&destination))];
    parts.extend(travel.map(|travel| format!("travelmode={travel}")));
    if !avoided.is_empty() {
        parts.push(format!("avoid={}", encoded(&avoided.join(","))));
    }
    Some(format!("{DIRECTIONS}&{}", parts.join("&")))
}

fn named_place(asked: &str) -> Option<String> {
    let asked = asked.trim();
    let labelled = asked
        .strip_suffix(')')
        .and_then(|open| open.split_once('('))
        .and_then(|(point, _)| point_on_the_map(point));
    labelled.or_else(|| (!asked.is_empty()).then(|| asked.to_owned()))
}

fn point_on_the_map(point: &str) -> Option<String> {
    let point = point.split(';').next().unwrap_or_default();
    let mut parts = point.split(',').map(str::trim);
    let (latitude, longitude) = (parts.next()?, parts.next()?);
    let (north, east) = (degrees(latitude)?, degrees(longitude)?);
    let on_earth = (-90.0..=90.0).contains(&north) && (-180.0..=180.0).contains(&east);
    let nowhere = north == 0.0 && east == 0.0;
    (on_earth && !nowhere).then(|| format!("{latitude},{longitude}"))
}

fn degrees(written: &str) -> Option<f64> {
    let plain = |byte: u8| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+');
    written
        .bytes()
        .all(plain)
        .then(|| written.parse().ok())
        .flatten()
}

fn param(asked: &str, name: &str) -> Option<String> {
    asked
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| decoded(value))
}

fn decoded(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| value.get(at + 1..at + 3))
            .flatten()
            .filter(|hex| hex.bytes().all(|digit| digit.is_ascii_hexdigit()))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[at], escaped) {
            (_, Some(byte)) => {
                plain.push(byte);
                at += 3;
            }
            (b'+', None) => {
                plain.push(b' ');
                at += 1;
            }
            (byte, None) => {
                plain.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&plain).into_owned()
}

fn encoded(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            safe.push(char::from(byte));
        } else {
            safe.push('%');
            safe.push(char::from(HEX[usize::from(byte >> 4)]));
            safe.push(char::from(HEX[usize::from(byte & 15)]));
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map_of(link: &str) -> String {
        web_map(link).unwrap_or_default()
    }

    fn searched(query: &str) -> String {
        format!("{SEARCH}&query={query}")
    }

    fn routed(rest: &str) -> String {
        format!("{DIRECTIONS}&destination={rest}")
    }

    #[test]
    fn a_point_on_the_map_is_searched_for() {
        assert_eq!(
            map_of("geo:37.7749,-122.4194"),
            searched("37.7749%2C-122.4194")
        );
        assert_eq!(
            map_of("GEO:37.7749,-122.4194?z=10"),
            searched("37.7749%2C-122.4194")
        );
        assert_eq!(
            map_of("geo:48.2010,16.3695,183;crs=wgs84;u=40"),
            searched("48.2010%2C16.3695")
        );
    }

    #[test]
    fn a_named_place_is_searched_for_over_its_point() {
        assert_eq!(
            map_of("geo:37.7749,-122.4194?z=10&q=restaurants"),
            searched("restaurants")
        );
        assert_eq!(
            map_of("geo:0,0?q=1600 Amphitheatre Parkway, Mountain+View, California"),
            searched("1600%20Amphitheatre%20Parkway%2C%20Mountain%20View%2C%20California")
        );
        assert_eq!(
            map_of("geo:0,0?q=Caf%C3%A9%20Central"),
            searched("Caf%C3%A9%20Central")
        );
    }

    #[test]
    fn a_labelled_point_is_searched_for_without_its_label() {
        assert_eq!(
            map_of("geo:0,0?q=-33.8666,151.1957(Google+Sydney)"),
            searched("-33.8666%2C151.1957")
        );
        assert_eq!(
            map_of("geo:0,0?q=Hall (east wing)"),
            searched("Hall%20%28east%20wing%29")
        );
    }

    #[test]
    fn a_route_asks_for_directions() {
        assert_eq!(
            map_of("google.navigation:q=Taronga+Zoo,+Sydney+Australia"),
            routed("Taronga%20Zoo%2C%20Sydney%20Australia")
        );
        assert_eq!(
            map_of("google.navigation:q=28.6139,77.2090&mode=w"),
            routed("28.6139%2C77.2090&travelmode=walking")
        );
        assert_eq!(
            map_of("google.navigation:?q=Connaught+Place&mode=l&avoid=tf"),
            routed("Connaught%20Place&travelmode=two-wheeler&avoid=tolls%2Cferries")
        );
        assert_eq!(
            map_of("google.navigation:q=Somewhere&mode=x&avoid=z"),
            routed("Somewhere")
        );
    }

    #[test]
    fn what_a_link_asks_for_cannot_add_to_the_map_address() {
        assert_eq!(
            map_of("geo:0,0?q=1st%20%26%20Pike%26origin%3Dhome%23x"),
            searched("1st%20%26%20Pike%26origin%3Dhome%23x")
        );
        assert_eq!(
            map_of("google.navigation:q=a%2Fb%3Fc%0Ad"),
            routed("a%2Fb%3Fc%0Ad")
        );
    }

    #[test]
    fn an_escape_that_is_not_two_hex_digits_is_kept_as_written() {
        assert_eq!(map_of("geo:0,0?q=a%+Fb"), searched("a%25%20Fb"));
        assert_eq!(map_of("geo:0,0?q=50%"), searched("50%25"));
        assert_eq!(map_of("geo:0,0?q=5%é"), searched("5%25%C3%A9"));
    }

    #[test]
    fn a_link_that_names_no_place_gives_no_map() {
        for link in [
            "",
            "geo:",
            "geo:0,0",
            "geo:0,0?z=4",
            "geo:0,0?q=",
            "geo:0,0?q=+",
            "geo:91,10",
            "geo:10,181",
            "geo:north,east",
            "geo:1e1,2e1",
            "geo:inf,nan",
            "geo:12",
            "google.navigation:",
            "google.navigation:mode=d",
            "google.navigation:q=",
        ] {
            assert_eq!(web_map(link), None, "{link}");
        }
    }

    #[test]
    fn other_links_give_no_map() {
        for link in [
            "https://example.org/maps",
            "google.streetview:cbll=46.414382,10.013988",
            "content://org.example/places/7",
            "intent://scan#Intent;end",
            "geo:0,0?q=a\nb",
        ] {
            assert_eq!(web_map(link), None, "{link}");
        }
    }

    #[test]
    fn a_link_too_long_for_the_map_gives_none() {
        let fits = format!("geo:0,0?q={}", "a".repeat(1900));
        assert!(web_map(&fits).is_some());
        let long = format!("geo:0,0?q={}", "a".repeat(2100));
        assert_eq!(web_map(&long), None);
        let huge = format!("geo:1,1?q={}", "a".repeat(LONGEST_LINK));
        assert_eq!(web_map(&huge), None);
    }
}
