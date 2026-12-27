pub struct Helper {
    pub name: &'static str,
    pub code: &'static str,
}

const fn helper(name: &'static str, code: &'static str) -> Helper {
    Helper { name, code }
}

pub static HELPERS: &[Helper] = &[
    helper(
        "notZero",
        "float notZero(float x_) {
    return abs(x_) < 0.00001 ? 0.00001 : x_;
}",
    ),
    helper(
        "flatAt",
        "vec2 flatAt(vec3 p_, vec3 n_) {
    vec3 a_ = abs(n_);
    if (a_.y > a_.x && a_.y > a_.z) {
        return p_.xz;
    }
    return a_.x > a_.z ? p_.zy : p_.xy;
}",
    ),
    helper(
        "seedOf",
        "float seedOf(vec3 p_) {
    vec3 q_ = fract(p_ * 0.1031);
    q_ += vec3(dot(q_, q_.zyx + vec3(31.32)));
    return fract((q_.x + q_.y) * q_.z);
}",
    ),
    helper(
        "seedsOf",
        "vec3 seedsOf(vec3 p_) {
    vec3 q_ = fract(p_ * vec3(0.1031, 0.1030, 0.0973));
    q_ += vec3(dot(q_, q_.yxz + vec3(33.33)));
    return fract((q_.xxy + q_.yxx) * q_.zyx);
}",
    ),
    helper(
        "noiseAt",
        "float noiseAt(vec3 p_) {
    vec3 c_ = floor(p_);
    vec3 f_ = p_ - c_;
    f_ = f_ * f_ * (vec3(3.0) - 2.0 * f_);
    float a_ = mix(seedOf(c_), seedOf(c_ + vec3(1.0, 0.0, 0.0)), f_.x);
    float b_ = mix(seedOf(c_ + vec3(0.0, 1.0, 0.0)), seedOf(c_ + vec3(1.0, 1.0, 0.0)), f_.x);
    float d_ = mix(seedOf(c_ + vec3(0.0, 0.0, 1.0)), seedOf(c_ + vec3(1.0, 0.0, 1.0)), f_.x);
    float e_ = mix(seedOf(c_ + vec3(0.0, 1.0, 1.0)), seedOf(c_ + vec3(1.0, 1.0, 1.0)), f_.x);
    return mix(mix(a_, b_, f_.y), mix(d_, e_, f_.y), f_.z);
}",
    ),
    helper(
        "cloudAt",
        "float cloudAt(vec3 p_, float detail_, float rough_, float bend_) {
    vec3 q_ = p_;
    if (abs(bend_) > 0.0001) {
        q_ += (vec3(noiseAt(p_ + vec3(5.2)), noiseAt(p_ + vec3(19.7)), noiseAt(p_ + vec3(47.1))) - vec3(0.5)) * bend_;
    }
    float sum_ = 0.0;
    float all_ = 0.0;
    float part_ = 1.0;
    for (int i_ = 0; i_ < 8; i_++) {
        float own_ = part_ * clamp(detail_ - float(i_), 0.0, 1.0);
        if (own_ <= 0.0) {
            break;
        }
        sum_ += own_ * noiseAt(q_);
        all_ += own_;
        part_ *= rough_;
        q_ = q_ * 2.03 + vec3(17.3);
    }
    return all_ > 0.0 ? sum_ / all_ : 0.5;
}",
    ),
    helper(
        "ridgeAt",
        "float ridgeAt(vec3 p_, float detail_, float sharp_) {
    vec3 q_ = p_;
    float sum_ = 0.0;
    float all_ = 0.0;
    float part_ = 1.0;
    for (int i_ = 0; i_ < 8; i_++) {
        float own_ = part_ * clamp(detail_ - float(i_), 0.0, 1.0);
        if (own_ <= 0.0) {
            break;
        }
        sum_ += own_ * pow(1.0 - abs(2.0 * noiseAt(q_) - 1.0), max(sharp_, 0.01));
        all_ += own_;
        part_ *= 0.5;
        q_ = q_ * 2.03 + vec3(17.3);
    }
    return all_ > 0.0 ? sum_ / all_ : 0.0;
}",
    ),
    helper(
        "cellAt",
        "vec3 cellAt(vec3 p_, float mess_) {
    vec3 c_ = floor(p_);
    vec3 f_ = p_ - c_;
    float one_ = 8.0;
    float two_ = 8.0;
    float own_ = 0.0;
    for (int x_ = -1; x_ <= 1; x_++) {
        for (int y_ = -1; y_ <= 1; y_++) {
            for (int z_ = -1; z_ <= 1; z_++) {
                vec3 s_ = vec3(float(x_), float(y_), float(z_));
                vec3 spot_ = s_ + mix(vec3(0.5), seedsOf(c_ + s_), mess_) - f_;
                float far_ = length(spot_);
                if (far_ < one_) {
                    two_ = one_;
                    one_ = far_;
                    own_ = seedOf(c_ + s_ + vec3(7.7));
                } else if (far_ < two_) {
                    two_ = far_;
                }
            }
        }
    }
    return vec3(one_, two_ - one_, own_);
}",
    ),
    helper(
        "waveAt",
        "float waveAt(float x_) {
    return 0.5 + 0.5 * sin(x_ * 6.2831853);
}",
    ),
    helper(
        "brickAt",
        "vec3 brickAt(vec2 p_, float long_, float gap_, float shift_) {
    float row_ = floor(p_.y);
    float wide_ = max(long_, 0.05);
    float x_ = p_.x / wide_ + shift_ * mod(row_, 2.0);
    float column_ = floor(x_);
    vec2 f_ = vec2((x_ - column_) * wide_, p_.y - row_);
    vec2 near_ = min(f_, vec2(wide_, 1.0) - f_);
    float edge_ = min(near_.x, near_.y);
    float half_ = max(gap_, 0.0001) * 0.5;
    return vec3(step(half_, edge_), ramp(half_, half_ * 3.0, edge_), seedOf(vec3(column_, row_, 3.0)));
}",
    ),
    helper(
        "combAt",
        "vec3 combAt(vec2 p_, float gap_) {
    vec2 cell_ = vec2(1.0, 1.7320508);
    vec2 a_ = mod(p_, cell_) - cell_ * 0.5;
    vec2 b_ = mod(p_ - cell_ * 0.5, cell_) - cell_ * 0.5;
    vec2 c_ = dot(a_, a_) < dot(b_, b_) ? a_ : b_;
    vec2 own_ = p_ - c_;
    vec2 d_ = abs(c_);
    float edge_ = 0.5 - max(d_.x, dot(d_, vec2(0.5, 0.8660254)));
    float half_ = max(gap_, 0.0001) * 0.5;
    vec3 name_ = vec3(floor(own_.x * 2.0 + 0.5), floor(own_.y * 2.0 + 0.5), 5.0);
    return vec3(step(half_, edge_), ramp(half_, half_ * 3.0, edge_), seedOf(name_));
}",
    ),
    helper(
        "lineAt",
        "float lineAt(vec2 p_, float width_) {
    vec2 f_ = abs(fract(p_ + vec2(0.5)) - vec2(0.5));
    return 1.0 - step(width_ * 0.5, min(f_.x, f_.y));
}",
    ),
    helper(
        "turnedAt",
        "vec3 turnedAt(vec3 p_, vec3 degrees_) {
    vec3 s_ = sin(degrees_ * 0.01745329);
    vec3 c_ = cos(degrees_ * 0.01745329);
    vec3 q_ = vec3(p_.x, c_.x * p_.y - s_.x * p_.z, s_.x * p_.y + c_.x * p_.z);
    q_ = vec3(c_.y * q_.x + s_.y * q_.z, q_.y, c_.y * q_.z - s_.y * q_.x);
    return vec3(c_.z * q_.x - s_.z * q_.y, s_.z * q_.x + c_.z * q_.y, q_.z);
}",
    ),
    helper(
        "spunAt",
        "vec2 spunAt(vec2 p_, float degrees_) {
    float s_ = sin(degrees_ * 0.01745329);
    float c_ = cos(degrees_ * 0.01745329);
    return vec2(c_ * p_.x - s_ * p_.y, s_ * p_.x + c_ * p_.y);
}",
    ),
    helper(
        "overlayOf",
        "vec3 overlayOf(vec3 a_, vec3 b_) {
    vec3 low_ = 2.0 * a_ * b_;
    vec3 high_ = vec3(1.0) - 2.0 * (vec3(1.0) - a_) * (vec3(1.0) - b_);
    return mix(low_, high_, step(vec3(0.5), a_));
}",
    ),
    helper(
        "tintOf",
        "vec3 tintOf(vec3 a_, vec3 b_) {
    vec3 own_ = toHue(b_);
    return fromHue(vec3(own_.x, own_.y, toHue(a_).z));
}",
    ),
    helper(
        "toHue",
        "vec3 toHue(vec3 c_) {
    vec4 p_ = c_.y < c_.z ? vec4(c_.z, c_.y, -1.0, 0.6666667) : vec4(c_.y, c_.z, 0.0, -0.3333333);
    vec4 q_ = c_.x < p_.x ? vec4(p_.x, p_.y, p_.w, c_.x) : vec4(c_.x, p_.y, p_.z, p_.x);
    float d_ = q_.x - min(q_.w, q_.y);
    return vec3(abs(q_.z + (q_.w - q_.y) / (6.0 * d_ + 0.00001)), d_ / (q_.x + 0.00001), q_.x);
}",
    ),
    helper(
        "fromHue",
        "vec3 fromHue(vec3 c_) {
    vec3 p_ = abs(fract(vec3(c_.x) + vec3(1.0, 0.6666667, 0.3333333)) * 6.0 - vec3(3.0));
    return c_.z * mix(vec3(1.0), clamp(p_ - vec3(1.0), vec3(0.0), vec3(1.0)), c_.y);
}",
    ),
    helper(
        "huedOf",
        "vec3 huedOf(vec3 c_, float turn_, float rich_, float bright_) {
    vec3 h_ = toHue(max(c_, vec3(0.0)));
    return fromHue(vec3(fract(h_.x + turn_), clamp(h_.y * rich_, 0.0, 1.0), h_.z * bright_));
}",
    ),
    helper(
        "partOf",
        "float partOf(float x_, float low_, float high_, float way_) {
    float t_ = clamp((x_ - low_) / max(high_ - low_, 0.0001), 0.0, 1.0);
    if (way_ > 1.5) {
        return step(high_, x_);
    }
    return way_ > 0.5 ? t_ * t_ * (3.0 - 2.0 * t_) : t_;
}",
    ),
    helper(
        "colorsOf",
        "vec3 colorsOf(float x_, vec3 a_, vec3 b_, float two_, vec3 c_, float three_, vec3 d_, float way_) {
    vec3 color_ = mix(a_, b_, partOf(x_, 0.0, two_, way_));
    color_ = mix(color_, c_, partOf(x_, two_, three_, way_));
    return mix(color_, d_, partOf(x_, three_, 1.0, way_));
}",
    ),
    helper(
        "heatOf",
        "vec3 heatOf(float degrees_) {
    float t_ = clamp(degrees_, 600.0, 20000.0) * 0.01;
    float red_ = t_ <= 66.0 ? 1.0 : clamp(1.2929 * pow(t_ - 60.0, -0.1332), 0.0, 1.0);
    float green_ = t_ <= 66.0 ? clamp(0.39008 * log(t_) - 0.63184, 0.0, 1.0) : clamp(1.12989 * pow(t_ - 60.0, -0.07551), 0.0, 1.0);
    float blue_ = t_ >= 66.0 ? 1.0 : (t_ <= 19.0 ? 0.0 : clamp(0.54321 * log(t_ - 10.0) - 1.19625, 0.0, 1.0));
    vec3 color_ = vec3(red_, green_, blue_);
    return color_ * color_ * clamp((degrees_ - 600.0) / 1400.0, 0.0, 1.0);
}",
    ),
];

fn uses(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + name.len()..].chars().next();
        before.is_none_or(|letter| !letter.is_alphanumeric() && letter != '_') && after == Some('(')
    })
}

pub fn needed(code: &str) -> String {
    let mut wanted: Vec<usize> = Vec::new();
    let mut open: Vec<&str> = vec![code];
    while let Some(code) = open.pop() {
        for (index, helper) in HELPERS.iter().enumerate() {
            if !wanted.contains(&index) && uses(code, helper.name) {
                wanted.push(index);
                open.push(helper.code);
            }
        }
    }
    let mut out = String::new();
    let mut left = wanted;
    left.sort_unstable();
    while !left.is_empty() {
        let ready = left.iter().position(|index| {
            let own = &HELPERS[*index];
            left.iter()
                .all(|other| other == index || !uses(own.code, HELPERS[*other].name))
        });
        let index = left.remove(ready.unwrap_or(0));
        out.push_str(HELPERS[index].code);
        out.push_str("\n\n");
    }
    out
}

pub fn is_taken(name: &str) -> bool {
    const WORDS: [&str; 44] = [
        "float",
        "int",
        "bool",
        "vec2",
        "vec3",
        "vec4",
        "void",
        "if",
        "else",
        "for",
        "while",
        "return",
        "uniform",
        "in",
        "out",
        "inout",
        "const",
        "struct",
        "true",
        "false",
        "break",
        "sin",
        "cos",
        "abs",
        "min",
        "max",
        "mix",
        "mod",
        "pow",
        "exp",
        "log",
        "sqrt",
        "sign",
        "step",
        "clamp",
        "length",
        "distance",
        "dot",
        "cross",
        "fract",
        "floor",
        "ramp",
        "fbm",
        "valueNoise",
    ];
    let swizzle = name.len() <= 4
        && ["xyzw", "rgba", "stpq"]
            .iter()
            .any(|set| name.chars().all(|letter| set.contains(letter)));
    swizzle
        || ["b", "c", "d"].contains(&name)
        || WORDS.contains(&name)
        || HELPERS.iter().any(|helper| helper.name == name)
}
