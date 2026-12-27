#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Type {
    One,
    Two,
    Three,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wants {
    Number,
    Share,
    Pair,
    Vector,
    Color,
    Place,
    Flat,
    Normal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Input,
    Value,
    Pattern,
    Math,
    Vector,
    Color,
    Surface,
}

#[derive(Debug)]
pub struct In {
    pub name: &'static str,
    pub wants: Wants,
    pub usual: [f32; 3],
}

#[derive(Debug)]
pub struct Out {
    pub name: &'static str,
    pub gives: Type,
    pub code: &'static str,
}

#[derive(Debug)]
pub struct Kind {
    pub id: &'static str,
    pub group: Group,
    pub ins: &'static [In],
    pub outs: &'static [Out],
    pub picks: &'static [(&'static str, &'static str)],
    pub round: bool,
}

impl Wants {
    pub fn kind(self) -> Type {
        match self {
            Self::Number | Self::Share => Type::One,
            Self::Pair | Self::Flat => Type::Two,
            Self::Vector | Self::Color | Self::Place | Self::Normal => Type::Three,
        }
    }

    pub fn is_given(self) -> bool {
        matches!(self, Self::Place | Self::Flat | Self::Normal)
    }
}

impl Type {
    pub fn count(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }
}

impl Group {
    pub const ALL: [(Self, &'static str); 7] = [
        (Self::Input, "input"),
        (Self::Value, "value"),
        (Self::Pattern, "pattern"),
        (Self::Math, "math"),
        (Self::Vector, "vector"),
        (Self::Color, "color"),
        (Self::Surface, "surface"),
    ];
}

const fn take(name: &'static str, wants: Wants, usual: [f32; 3]) -> In {
    In { name, wants, usual }
}

const fn num(name: &'static str, usual: f32) -> In {
    take(name, Wants::Number, [usual; 3])
}

const fn share(name: &'static str, usual: f32) -> In {
    take(name, Wants::Share, [usual; 3])
}

const fn give(name: &'static str, gives: Type, code: &'static str) -> Out {
    Out { name, gives, code }
}

const fn kind(id: &'static str, group: Group, ins: &'static [In], outs: &'static [Out]) -> Kind {
    Kind {
        id,
        group,
        ins,
        outs,
        picks: &[],
        round: false,
    }
}

const fn round(kind: Kind) -> Kind {
    Kind { round: true, ..kind }
}

const fn pick(kind: Kind, picks: &'static [(&'static str, &'static str)]) -> Kind {
    Kind { picks, ..kind }
}

const AT: In = take("at", Wants::Place, [0.0; 3]);
const FLAT: In = take("at", Wants::Flat, [0.0; 3]);
const NORMAL: In = take("normal", Wants::Normal, [0.0; 3]);
const COLOR: In = take("color", Wants::Color, [0.8; 3]);

use Group::{Color, Input, Math, Pattern, Surface, Value, Vector};
use Type::{One, Three, Two};

pub const OUTPUT: &str = "output";
pub const BUMP: &str = "bump";
pub const OWN: &str = "code";
pub const WHOLE: &str = "whole";
pub const VALUES: [&str; 4] = ["number", "pair", "arrow", "paint"];

pub static KINDS: &[Kind] = &[
    round(kind(
        OUTPUT,
        Surface,
        &[
            COLOR,
            share("roughness", 0.5),
            share("metal", 0.0),
            take("glow", Wants::Color, [0.0; 3]),
            num("power", 1.0),
            share("shade", 1.0),
            NORMAL,
        ],
        &[],
    )),
    round(kind(
        BUMP,
        Surface,
        &[
            num("height", 0.0),
            num("strength", 1.0),
            num("step", 0.01),
            NORMAL,
        ],
        &[give("normal", Three, "")],
    )),
    round(kind(
        "normals",
        Surface,
        &[
            NORMAL,
            take("other", Wants::Normal, [0.0; 3]),
            share("amount", 0.5),
        ],
        &[give("normal", Three, "normalize(mix({0}, {1}, {2}))")],
    )),
    round(kind(
        "rim",
        Surface,
        &[num("power", 3.0), NORMAL],
        &[
            give(
                "rim",
                One,
                "pow(clamp(1.0 - abs(dot({1}, dress.view)), 0.0, 1.0), max({0}, 0.01))",
            ),
            give("facing", One, "abs(dot({1}, dress.view))"),
        ],
    )),
    kind(
        "place",
        Input,
        &[],
        &[
            give("place", Three, "dress.place"),
            give("x", One, "dress.place.x"),
            give("y", One, "dress.place.y"),
            give("z", One, "dress.place.z"),
        ],
    ),
    pick(
        kind("flat", Input, &[], &[give("flat", Two, "")]),
        &[
            ("surface", "flatAt(dress.place, dress.normal)"),
            ("top", "dress.place.xz"),
            ("front", "dress.place.xy"),
            ("side", "dress.place.zy"),
            ("uv", "dress.uv"),
        ],
    ),
    round(kind(
        "normal",
        Input,
        &[],
        &[
            give("normal", Three, "dress.normal"),
            give("up", One, "clamp(dress.normal.y, 0.0, 1.0)"),
        ],
    )),
    round(kind("view", Input, &[], &[give("view", Three, "dress.view")])),
    kind(
        "time",
        Input,
        &[num("speed", 1.0)],
        &[
            give("time", One, "dress.time * {0}"),
            give("wave", One, "0.5 + 0.5 * sin(dress.time * {0})"),
            give("saw", One, "fract(dress.time * {0})"),
        ],
    ),
    kind(
        "away",
        Input,
        &[num("from", 5.0), num("to", 30.0)],
        &[
            give("away", One, "dress.away"),
            give(
                "fade",
                One,
                "clamp((dress.away - {0}) / max({1} - {0}, 0.0001), 0.0, 1.0)",
            ),
        ],
    ),
    kind(
        "material",
        Input,
        &[],
        &[
            give("color", Three, "dress.color"),
            give("roughness", One, "dress.roughness"),
            give("metal", One, "dress.metal"),
        ],
    ),
    kind(
        "number",
        Value,
        &[num("value", 1.0)],
        &[give("value", One, "{0}")],
    ),
    kind(
        "pair",
        Value,
        &[take("value", Wants::Pair, [1.0; 3])],
        &[give("value", Two, "{0}")],
    ),
    kind(
        "arrow",
        Value,
        &[take("value", Wants::Vector, [0.0, 1.0, 0.0])],
        &[give("value", Three, "{0}")],
    ),
    kind(
        "paint",
        Value,
        &[take("color", Wants::Color, [0.9, 0.45, 0.15])],
        &[give("color", Three, "{0}")],
    ),
    kind(
        "noise",
        Pattern,
        &[
            AT,
            num("scale", 3.0),
            num("detail", 3.0),
            share("rough", 0.5),
            num("bend", 0.0),
        ],
        &[
            give("value", One, "cloudAt({0} * {1}, {2}, {3}, {4})"),
            give(
                "color",
                Three,
                "vec3(cloudAt({0} * {1}, {2}, {3}, {4}), cloudAt({0} * {1} + vec3(31.7), {2}, {3}, {4}), cloudAt({0} * {1} + vec3(73.1), {2}, {3}, {4}))",
            ),
        ],
    ),
    kind(
        "ridges",
        Pattern,
        &[AT, num("scale", 2.0), num("detail", 4.0), num("sharp", 2.0)],
        &[give("value", One, "ridgeAt({0} * {1}, {2}, {3})")],
    ),
    kind(
        "cells",
        Pattern,
        &[AT, num("scale", 3.0), share("mess", 1.0)],
        &[
            give("distance", One, "cellAt({0} * {1}, {2}).x"),
            give("edge", One, "cellAt({0} * {1}, {2}).y"),
            give("random", One, "cellAt({0} * {1}, {2}).z"),
        ],
    ),
    pick(
        kind(
            "waves",
            Pattern,
            &[AT, num("scale", 2.0), num("bend", 0.0), num("shift", 0.0)],
            &[give("value", One, "")],
        ),
        &[
            (
                "bands",
                "waveAt(({0}.x + {0}.y + {0}.z) * {1} + {2} * noiseAt({0} * {1}) + {3})",
            ),
            (
                "rings",
                "waveAt(length({0}.xz) * {1} + {2} * noiseAt({0} * {1}) + {3})",
            ),
            (
                "balls",
                "waveAt(length({0}) * {1} + {2} * noiseAt({0} * {1}) + {3})",
            ),
            ("up", "waveAt({0}.y * {1} + {2} * noiseAt({0} * {1}) + {3})"),
            (
                "zigzag",
                "abs(fract(({0}.x + {0}.y + {0}.z) * {1} + {2} * noiseAt({0} * {1}) + {3}) * 2.0 - 1.0)",
            ),
        ],
    ),
    kind(
        "checker",
        Pattern,
        &[FLAT, num("scale", 2.0)],
        &[give(
            "value",
            One,
            "mod(floor({0}.x * {1}) + floor({0}.y * {1}), 2.0)",
        )],
    ),
    kind(
        "bricks",
        Pattern,
        &[
            FLAT,
            num("scale", 3.0),
            num("long", 2.0),
            num("gap", 0.06),
            share("shift", 0.5),
        ],
        &[
            give("brick", One, "brickAt({0} * {1}, {2}, {3}, {4}).x"),
            give("height", One, "brickAt({0} * {1}, {2}, {3}, {4}).y"),
            give("random", One, "brickAt({0} * {1}, {2}, {3}, {4}).z"),
        ],
    ),
    kind(
        "hexagons",
        Pattern,
        &[FLAT, num("scale", 3.0), num("gap", 0.06)],
        &[
            give("tile", One, "combAt({0} * {1}, {2}).x"),
            give("height", One, "combAt({0} * {1}, {2}).y"),
            give("random", One, "combAt({0} * {1}, {2}).z"),
        ],
    ),
    kind(
        "dots",
        Pattern,
        &[FLAT, num("scale", 3.0), share("size", 0.3), share("soft", 0.05)],
        &[give(
            "value",
            One,
            "1.0 - ramp({2} - {3}, {2} + {3} + 0.0001, length(fract({0} * {1}) - vec2(0.5)))",
        )],
    ),
    kind(
        "lines",
        Pattern,
        &[FLAT, num("scale", 2.0), share("width", 0.06)],
        &[give("value", One, "lineAt({0} * {1}, {2})")],
    ),
    pick(
        kind(
            "gradient",
            Pattern,
            &[AT, num("from", 0.0), num("to", 1.0)],
            &[give("value", One, "")],
        ),
        &[
            ("up", "clamp(({0}.y - {1}) / notZero({2} - {1}), 0.0, 1.0)"),
            ("x", "clamp(({0}.x - {1}) / notZero({2} - {1}), 0.0, 1.0)"),
            ("z", "clamp(({0}.z - {1}) / notZero({2} - {1}), 0.0, 1.0)"),
            (
                "middle",
                "clamp((length({0}) - {1}) / notZero({2} - {1}), 0.0, 1.0)",
            ),
            ("around", "fract(atan({0}.z, {0}.x) * 0.1591549 + 0.5)"),
        ],
    ),
    kind(
        "random",
        Pattern,
        &[AT, num("scale", 8.0)],
        &[
            give("value", One, "seedOf(floor({0} * {1}))"),
            give("color", Three, "seedsOf(floor({0} * {1}))"),
        ],
    ),
    pick(
        kind(
            "math",
            Math,
            &[num("a", 0.5), num("b", 0.5)],
            &[give("value", One, "")],
        ),
        &[
            ("add", "{0} + {1}"),
            ("subtract", "{0} - {1}"),
            ("multiply", "{0} * {1}"),
            ("divide", "{0} / notZero({1})"),
            ("power", "pow(max({0}, 0.0), {1})"),
            ("least", "min({0}, {1})"),
            ("most", "max({0}, {1})"),
            ("less", "step({0}, {1})"),
            ("more", "step({1}, {0})"),
            ("rest", "mod({0}, notZero({1}))"),
            ("snap", "floor({0} / notZero({1}) + 0.5) * {1}"),
            ("pingpong", "abs(mod({0} + {1}, notZero(2.0 * {1})) - {1})"),
            ("angle", "atan({0}, notZero({1}))"),
            ("sine", "sin({0} * {1})"),
            ("cosine", "cos({0} * {1})"),
            ("absolute", "abs({0})"),
            ("root", "sqrt(max({0}, 0.0))"),
            ("logarithm", "log(max({0}, 0.0001))"),
            ("exponent", "exp(min({0}, 40.0))"),
            ("floor", "floor({0})"),
            ("ceiling", "ceil({0})"),
            ("round", "floor({0} + 0.5)"),
            ("fraction", "fract({0})"),
            ("sign", "sign({0})"),
        ],
    ),
    kind(
        "invert",
        Math,
        &[num("value", 0.0)],
        &[give("value", One, "1.0 - {0}")],
    ),
    pick(
        kind(
            "range",
            Math,
            &[
                num("value", 0.5),
                num("from", 0.0),
                num("to", 1.0),
                num("low", 0.0),
                num("high", 1.0),
            ],
            &[give("value", One, "")],
        ),
        &[
            (
                "held",
                "mix({3}, {4}, clamp(({0} - {1}) / notZero({2} - {1}), 0.0, 1.0))",
            ),
            (
                "smooth",
                "mix({3}, {4}, ramp(0.0, 1.0, ({0} - {1}) / notZero({2} - {1})))",
            ),
            ("free", "mix({3}, {4}, ({0} - {1}) / notZero({2} - {1}))"),
        ],
    ),
    kind(
        "limit",
        Math,
        &[num("value", 0.5), num("low", 0.0), num("high", 1.0)],
        &[give("value", One, "clamp({0}, {1}, max({1}, {2}))")],
    ),
    kind(
        "edge",
        Math,
        &[num("value", 0.5), num("where", 0.5), share("soft", 0.05)],
        &[give(
            "value",
            One,
            "ramp({1} - {2} - 0.0001, {1} + {2} + 0.0001, {0})",
        )],
    ),
    kind(
        "steps",
        Math,
        &[num("value", 0.5), num("count", 4.0)],
        &[give(
            "value",
            One,
            "floor({0} * max({1}, 1.0)) / max({1} - 1.0, 1.0)",
        )],
    ),
    kind(
        "blend",
        Math,
        &[num("a", 0.0), num("b", 1.0), share("amount", 0.5)],
        &[give("value", One, "mix({0}, {1}, {2})")],
    ),
    pick(
        kind(
            "vectors",
            Vector,
            &[
                take("a", Wants::Vector, [0.0; 3]),
                take("b", Wants::Vector, [1.0; 3]),
            ],
            &[
                give("vector", Three, ""),
                give("dot", One, "dot({0}, {1})"),
                give("distance", One, "distance({0}, {1})"),
            ],
        ),
        &[
            ("add", "{0} + {1}"),
            ("subtract", "{0} - {1}"),
            ("multiply", "{0} * {1}"),
            ("cross", "cross({0}, {1})"),
            ("reflect", "reflect({0}, normalize({1} + vec3(0.000001)))"),
            ("least", "min({0}, {1})"),
            ("most", "max({0}, {1})"),
            ("rest", "mod({0}, max(abs({1}), vec3(0.0001)))"),
            ("normalize", "normalize({0} + vec3(0.000001))"),
            ("absolute", "abs({0})"),
            ("fraction", "fract({0})"),
            ("floor", "floor({0})"),
        ],
    ),
    kind(
        "stretch",
        Vector,
        &[take("vector", Wants::Vector, [1.0; 3]), num("by", 1.0)],
        &[
            give("vector", Three, "{0} * {1}"),
            give("length", One, "length({0} * {1})"),
        ],
    ),
    kind(
        "split",
        Vector,
        &[take("vector", Wants::Vector, [0.0; 3])],
        &[
            give("x", One, "{0}.x"),
            give("y", One, "{0}.y"),
            give("z", One, "{0}.z"),
        ],
    ),
    kind(
        "join",
        Vector,
        &[num("x", 0.0), num("y", 0.0), num("z", 0.0)],
        &[
            give("vector", Three, "vec3({0}, {1}, {2})"),
            give("pair", Two, "vec2({0}, {1})"),
        ],
    ),
    kind(
        "move",
        Vector,
        &[
            AT,
            take("move", Wants::Vector, [0.0; 3]),
            take("turn", Wants::Vector, [0.0; 3]),
            take("size", Wants::Vector, [1.0; 3]),
        ],
        &[give("at", Three, "turnedAt({0} * {3}, {2}) + {1}")],
    ),
    kind(
        "spin",
        Vector,
        &[FLAT, num("degrees", 45.0), take("middle", Wants::Pair, [0.0; 3])],
        &[give("at", Two, "spunAt({0} - {2}, {1}) + {2}")],
    ),
    kind(
        "polar",
        Vector,
        &[FLAT, take("middle", Wants::Pair, [0.0; 3])],
        &[
            give("radius", One, "length({0} - {1})"),
            give(
                "angle",
                One,
                "fract(atan({0}.y - {1}.y, {0}.x - {1}.x) * 0.1591549 + 0.5)",
            ),
        ],
    ),
    kind(
        "warp",
        Vector,
        &[AT, num("strength", 0.3), num("scale", 2.0)],
        &[give(
            "at",
            Three,
            "{0} + (vec3(noiseAt({0} * {2}), noiseAt({0} * {2} + vec3(17.3)), noiseAt({0} * {2} + vec3(41.9))) - vec3(0.5)) * (2.0 * {1})",
        )],
    ),
    kind(
        "repeat",
        Vector,
        &[AT, num("size", 1.0)],
        &[
            give("at", Three, "(fract({0} / notZero({1})) - vec3(0.5)) * {1}"),
            give("random", One, "seedOf(floor({0} / notZero({1})))"),
        ],
    ),
    pick(
        kind(
            "mix",
            Color,
            &[
                share("amount", 0.5),
                take("a", Wants::Color, [0.05; 3]),
                take("b", Wants::Color, [0.9; 3]),
            ],
            &[give("color", Three, "")],
        ),
        &[
            ("plain", "mix({1}, {2}, {0})"),
            ("multiply", "mix({1}, {1} * {2}, {0})"),
            (
                "screen",
                "mix({1}, vec3(1.0) - (vec3(1.0) - {1}) * (vec3(1.0) - {2}), {0})",
            ),
            ("overlay", "mix({1}, overlayOf({1}, {2}), {0})"),
            ("add", "{1} + {2} * {0}"),
            ("subtract", "max({1} - {2} * {0}, vec3(0.0))"),
            ("darken", "mix({1}, min({1}, {2}), {0})"),
            ("lighten", "mix({1}, max({1}, {2}), {0})"),
            ("difference", "mix({1}, abs({1} - {2}), {0})"),
            ("divide", "mix({1}, {1} / max({2}, vec3(0.0001)), {0})"),
            (
                "dodge",
                "mix({1}, min({1} / max(vec3(1.0) - {2}, vec3(0.0001)), vec3(1.0)), {0})",
            ),
            (
                "burn",
                "mix({1}, vec3(1.0) - min((vec3(1.0) - {1}) / max({2}, vec3(0.0001)), vec3(1.0)), {0})",
            ),
            (
                "softlight",
                "mix({1}, (vec3(1.0) - 2.0 * {2}) * {1} * {1} + 2.0 * {2} * {1}, {0})",
            ),
            ("tint", "mix({1}, tintOf({1}, {2}), {0})"),
        ],
    ),
    pick(
        kind(
            "colors",
            Color,
            &[
                share("value", 0.5),
                take("first", Wants::Color, [0.02, 0.03, 0.08]),
                take("second", Wants::Color, [0.55, 0.08, 0.05]),
                share("place2", 0.35),
                take("third", Wants::Color, [0.95, 0.45, 0.08]),
                share("place3", 0.7),
                take("fourth", Wants::Color, [1.0, 0.9, 0.6]),
            ],
            &[give("color", Three, "")],
        ),
        &[
            ("straight", "colorsOf({0}, {1}, {2}, {3}, {4}, {5}, {6}, 0.0)"),
            ("smooth", "colorsOf({0}, {1}, {2}, {3}, {4}, {5}, {6}, 1.0)"),
            ("sharp", "colorsOf({0}, {1}, {2}, {3}, {4}, {5}, {6}, 2.0)"),
        ],
    ),
    kind(
        "hue",
        Color,
        &[COLOR, num("turn", 0.0), num("rich", 1.0), num("bright", 1.0)],
        &[give("color", Three, "huedOf({0}, {1}, {2}, {3})")],
    ),
    kind(
        "contrast",
        Color,
        &[COLOR, num("bright", 0.0), num("contrast", 1.0)],
        &[give(
            "color",
            Three,
            "max(({0} - vec3(0.5)) * {2} + vec3(0.5 + {1}), vec3(0.0))",
        )],
    ),
    kind(
        "grey",
        Color,
        &[COLOR],
        &[give("value", One, "dot({0}, vec3(0.2126, 0.7152, 0.0722))")],
    ),
    kind(
        "negative",
        Color,
        &[COLOR, share("amount", 1.0)],
        &[give("color", Three, "mix({0}, vec3(1.0) - {0}, {1})")],
    ),
    kind(
        "fromhue",
        Color,
        &[share("hue", 0.6), share("rich", 0.8), num("bright", 1.0)],
        &[give("color", Three, "fromHue(vec3({0}, {1}, {2}))")],
    ),
    kind(
        "heat",
        Color,
        &[num("degrees", 2500.0), num("power", 1.0)],
        &[give("color", Three, "heatOf({0}) * {1}")],
    ),
    pick(
        kind(
            OWN,
            Math,
            &[
                take("a", Wants::Vector, [0.0; 3]),
                take("b", Wants::Vector, [0.0; 3]),
                num("c", 0.0),
                num("d", 0.0),
            ],
            &[give("vector", Three, ""), give("value", One, "")],
        ),
        &[("vector", ""), ("value", "")],
    ),
    round(kind(
        WHOLE,
        Math,
        &[],
        &[
            give("color", Three, ""),
            give("glow", Three, ""),
            give("roughness", One, ""),
            give("metal", One, ""),
            give("shade", One, ""),
            give("normal", Three, ""),
        ],
    )),
];

pub fn find(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.id == id)
}
