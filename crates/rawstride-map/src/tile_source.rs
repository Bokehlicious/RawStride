use crate::TileId;

const HTTPS: &str = "https://";

/// The configurable address and attribution of a map tile provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileSource {
    template: String,
    attribution: String,
    max_zoom: u8,
}

impl TileSource {
    pub fn openstreetmap() -> Self {
        Self {
            template: "https://tile.openstreetmap.org/{z}/{x}/{y}.png".into(),
            attribution: "© OpenStreetMap contributors".into(),
            max_zoom: 19,
        }
    }

    pub fn parse(template: &str, attribution: &str, max_zoom: u8) -> Option<Self> {
        if max_zoom > 22 || !template.bytes().all(|byte| byte.is_ascii_graphic()) {
            return None;
        }
        let (host, mut path) = template.strip_prefix(HTTPS)?.split_once('/')?;
        if host.is_empty() || host.contains(['{', '}']) {
            return None;
        }
        let mut seen = [false; 3];
        while let Some((before, after)) = path.split_once('{') {
            if before.contains('}') {
                return None;
            }
            let (placeholder, rest) = after.split_once('}')?;
            let [z, x, y] = &mut seen;
            let used = match placeholder {
                "z" => z,
                "x" => x,
                "y" => y,
                _ => return None,
            };
            if std::mem::replace(used, true) {
                return None;
            }
            path = rest;
        }
        if path.contains('}') || !seen.into_iter().all(|used| used) {
            return None;
        }
        Some(Self {
            template: template.into(),
            attribution: attribution.into(),
            max_zoom,
        })
    }

    pub fn template(&self) -> &str {
        &self.template
    }

    pub fn attribution(&self) -> &str {
        &self.attribution
    }

    pub fn max_zoom(&self) -> u8 {
        self.max_zoom
    }

    pub fn host(&self) -> &str {
        self.address_parts().0
    }

    pub fn path(&self, tile: TileId) -> String {
        self.address_parts()
            .1
            .replace("{z}", &tile.z.to_string())
            .replace("{x}", &tile.x.to_string())
            .replace("{y}", &tile.y.to_string())
    }

    pub fn cache_key(&self) -> String {
        format!("{:016x}", fnv1a(self.template.as_bytes()))
    }

    fn address_parts(&self) -> (&str, &str) {
        // Both constructors give the template an HTTPS prefix and a path.
        let address = self.template.strip_prefix(HTTPS).unwrap_or_default();
        address.split_at(address.find('/').unwrap_or(address.len()))
    }
}

pub(super) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}
