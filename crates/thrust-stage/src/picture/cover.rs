use super::Show;
use super::painter::Painter;
use thrust_core::Result;
use thrust_gl::{Environment, SurfaceShader};
use thrust_play::shade::Shade;

const BACK: &str = "
float backCurve(float shown) {
    float low = 0.0;
    float high = 1.0;
    for (int step = 0; step < 14; step++) {
        float x = (low + high) * 0.5;
        float x2 = x * x;
        float x4 = x2 * x2;
        float y = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
        if (y < shown) low = x; else high = x;
    }
    return (low + high) * 0.5;
}

vec3 backLight(vec3 shown) {
    mat3 outside = mat3(1.19688, -0.0528969, -0.0529716, -0.0980209, 1.1519, -0.0980434, -0.0990297, -0.0989612, 1.15107);
    mat3 inside = mat3(0.842479, 0.0423283, 0.0423757, 0.0784336, 0.878468, 0.0784336, 0.0792237, 0.0791661, 0.879142);
    vec3 color = inverse(outside) * shown;
    float grey = dot(shown, vec3(0.2126, 0.7152, 0.0722));
    vec3 bent = color;
    for (int step = 0; step < 24; step++) {
        bent = pow(max(grey + (color - grey) / 1.36, 0.0) / 1.13, vec3(1.0 / 1.42));
        grey = mix(grey, dot(bent, vec3(0.2126, 0.7152, 0.0722)), 0.7);
    }
    vec3 code = vec3(backCurve(bent.x), backCurve(bent.y), backCurve(bent.z));
    return max(inverse(inside) * exp2(code * 16.5 - 12.47393), 0.0);
}
";

const KINDS: [(&str, &str); 10] = [
    ("color", "pow(max(dress.color, 0.0), vec3(1.0 / 2.2))"),
    ("normal", "normalize(dress.normal) * 0.5 + 0.5"),
    ("depth", "vec3(10.0 / (10.0 + dress.away))"),
    ("rough", "vec3(clamp(dress.roughness, 0.0, 1.0))"),
    ("metal", "vec3(clamp(dress.metal, 0.0, 1.0))"),
    ("shade", "vec3(clamp(dress.shade, 0.0, 1.0))"),
    (
        "glow",
        "pow(max(dress.glow, 0.0) / (1.0 + max(dress.glow, 0.0)), vec3(1.0 / 2.2))",
    ),
    (
        "shadow",
        "vec3(sunVisibility(dress.place - frame.anchor.xyz, normalize(dress.normal), dress.away * dot(-dress.view, frame.forward)))",
    ),
    ("place", "fract(dress.place)"),
    ("uv", "vec3(fract(dress.uv), 0.0)"),
];

const LIT: [(&str, &str); 2] = [
    (
        "light",
        "dress.color = vec3(0.6); dress.metal = 0.0; dress.roughness = 1.0; dress.glow = vec3(0.0);",
    ),
    (
        "mirror",
        "dress.color = vec3(0.9); dress.metal = 1.0; dress.roughness = 0.05; dress.glow = vec3(0.0);",
    ),
];

pub fn wrap(kind: &str, own: Option<&str>) -> Option<String> {
    let start = own.map(|own| own.replace("dressSurface", "coveredSurface"));
    let call = if own.is_some() {
        "coveredSurface(dress);"
    } else {
        ""
    };
    let start = start.unwrap_or_default();
    if let Some((_, code)) = LIT.iter().find(|(name, _)| *name == kind) {
        return Some(format!(
            "{start}\nvoid dressSurface(inout Dress dress) {{\n{call}\n{code}\n}}\n"
        ));
    }
    let (_, shown) = KINDS.iter().find(|(name, _)| *name == kind)?;
    Some(format!(
        "{start}\n{BACK}\nvoid dressSurface(inout Dress dress) {{\n{call}\nvec3 shown = clamp({shown}, 0.0, 1.0) * 0.9;\n\
        dress.glow = backLight(shown) / frame.exposure;\ndress.color = vec3(0.0);\ndress.metal = 0.0;\ndress.shade = 0.0;\n\
        dress.roughness = 1.0;\ndress.normal = -frame.light;\n}}\n"
    ))
}

pub fn wrapped(kind: Option<&str>, shader: SurfaceShader) -> SurfaceShader {
    let source = kind.and_then(|kind| wrap(kind, Some(&shader.source)));
    match source {
        Some(source) => SurfaceShader {
            name: shader.name,
            source: source.into(),
        },
        None => shader,
    }
}

pub fn clear_air(kind: &str, environment: &mut Environment) {
    if LIT.iter().all(|(name, _)| *name != kind) {
        environment.mist = 0.0;
        environment.rain = 0.0;
        environment.wetness = 0.0;
        environment.snow = 0.0;
        environment.snowfall = 0.0;
    }
}

impl Show {
    pub fn cover(&mut self, kind: &str) {
        let kind = Some(kind.to_owned()).filter(|kind| wrap(kind, None).is_some());
        if self.dresses.cover != kind {
            self.grounds.cover(kind.clone());
            self.dresses.cover = kind;
            self.stale = true;
        }
    }

    pub(super) fn covered(&mut self, own: Option<&Shade>) -> Result<Option<usize>> {
        let Some(kind) = self.dresses.cover.clone().filter(|_| !self.renderer.is_fixed()) else {
            return Ok(None);
        };
        let Some(source) = wrap(&kind, own.map(|own| own.source.as_str())) else {
            return Ok(None);
        };
        let shade = Shade {
            source,
            ..Shade::default()
        };
        let made = self.dresses.make(&mut self.renderer, "buffer", &shade);
        if made.as_ref().is_err_and(|error| error.code == "raster.limit") {
            self.worn_out = true;
        }
        made.map(Some)
    }

    pub(super) fn cover_all(&mut self, count: usize) -> Result<()> {
        let Some(shader) = self.covered(None)? else {
            return Ok(());
        };
        (0..count)
            .try_for_each(|material| Painter::dress(&mut self.renderer, material, Some(shader), [0.0; 8]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_shows_what_the_own_shader_made() {
        let own = "void dressSurface(inout Dress dress) { dress.metal = 1.0; }";
        let text = wrap("metal", Some(own)).unwrap();
        assert!(text.contains("void coveredSurface(inout Dress dress) { dress.metal"));
        assert_eq!(text.matches("void dressSurface").count(), 1);
        assert!(wrap("", None).is_none() && !wrap("light", None).unwrap().contains("covered"));
    }
}
