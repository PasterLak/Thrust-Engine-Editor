use std::fmt::Write;
use std::path::Path;
use std::{env, fs, io};
use thrust_play_build::dotnet;
use thrust_play_build::script::thrust::known::{self, Command, Kind};

mod given {
    include!("given.rs");
}

include!("cost.rs");

const RUST: &[(&str, &str)] = &[
    ("put", "me.put(Vec3::new(1.0, 2.0, 3.0))"),
    ("move", "me.shift(1.0, 0.5, 0.25)"),
    ("push", "{ me.push(0.5, 1.0); me.push_deep(0.25) }"),
    ("set_velocity", "me.set_velocity(Vec3::new(1.0, 2.0, 3.0))"),
    ("velocity", "me.speed()"),
    ("jump_up", "me.jump(4.0)"),
    ("paint", "me.color(0.2, 0.4, 0.6)"),
    ("hide", "me.hide(true)"),
    ("show", "me.hide(false)"),
    ("set_picture", "me.picture(\"a.png\")"),
    ("set_figure", "me.figure(\"circle\")"),
    ("set_frame", "me.frame(2.0)"),
    ("set_layer", "me.layer(3.0)"),
    ("set_sparks", "me.sparks(9.0)"),
    ("say", "me.say(\"Hello\", Some(0.5))"),
    ("play_sound", "me.sound(\"a.ogg\")"),
    ("stop_sounds", "me.quiet()"),
    ("set_volume", "me.volume(40.0)"),
    ("start_film", "me.film_to(0.5)"),
    ("go_to_scene", "me.scene(\"next\")"),
    ("distance_to", "me.distance(\"Door\")"),
    ("mouse_at", "me.mouse().extend(0.0)"),
    ("rotate", "me.rotate(15.0, me.axis(\"x\"))"),
    ("set_turn", "me.set_rotation(20.0, me.axis(\"z\"))"),
    ("rotation_of", "me.rotation(me.axis(\"z\"))"),
    ("turn_all", "me.rotate_to(10.0, 20.0, 30.0)"),
    ("spin_body", "me.spin_body(45.0, me.axis(\"y\"))"),
    ("open_menu", "me.open_menu(\"Pause\", true)"),
    ("close_menu", "me.open_menu(\"Pause\", false)"),
    ("nearest_body", "me.nearest_body(900.0, \"\") as f32"),
    ("body_ahead", "me.body_ahead(900.0, \"\") as f32"),
    ("body_position", "me.body_position(2).unwrap_or_default()"),
    ("pull_body", "me.pull_body(2, Vec3::new(1.0, 2.0, 3.0), 5.0)"),
    ("throw_body", "me.throw_body(2, Vec3::new(3.0, 2.0, 1.0))"),
    ("from_own", "me.from_own(Vec3::new(0.0, 0.0, -2.0))"),
    ("into_own", "me.into_own(Vec3::new(1.0, 2.0, 3.0))"),
    ("shake_camera", "me.shake_camera(0.3, 0.5)"),
    ("deed_done", "me.end_deed(true)"),
    ("deed_failed", "me.end_deed(false)"),
];

fn pascal(name: &str) -> String {
    let words = name.split('_').map(|word| {
        let (first, rest) = word.split_at(1);
        first.to_uppercase() + rest
    });
    words.collect()
}

fn float(word: &str) -> String {
    if word.contains('.') || word.parse::<f32>().is_err() {
        word.into()
    } else {
        format!("{word}.0")
    }
}

struct Call<'l> {
    command: &'static Command,
    line: &'l str,
    given: Vec<&'l str>,
    fact: bool,
}

impl Call<'_> {
    fn text(&self, change: impl Fn(&str) -> String) -> String {
        let all = self.given.iter().map(|word| match word.strip_prefix('\'') {
            Some(_) => word.replace('\'', "\""),
            None if self.fact => format!("\"{word}\""),
            None => change(word),
        });
        all.collect::<Vec<_>>().join(", ")
    }

    fn thrust(&self) -> String {
        let given = if self.fact {
            self.given.join(", ")
        } else {
            self.text(str::to_owned)
        };
        let call = format!("{}({given})", self.command.name);
        match self.command.gives {
            Kind::Nothing => call,
            Kind::Number => format!("number = {call}"),
            Kind::Flag => format!("if {call} {{ number = 1 }} else {{ number = 0 }}"),
            Kind::Vector => format!("spot = {call}"),
            Kind::List | Kind::Things => format!("said = \"{{{call}}}\""),
            Kind::Any => format!("number = {call}"),
            _ => format!("said = {call}"),
        }
    }

    fn lua(&self) -> String {
        let call = format!("self:{}({})", self.command.lua, self.text(str::to_owned));
        match self.command.gives {
            Kind::Nothing => call,
            Kind::Number | Kind::Any => format!("self.number = {call}"),
            Kind::Flag => format!("self.number = {call} and 1 or 0"),
            Kind::Vector => format!("self.spot = {call}"),
            Kind::List | Kind::Things => format!("self.said = table.concat({call}, \", \")"),
            _ => format!("self.said = {call}"),
        }
    }

    fn sharp(&self) -> String {
        let name = pascal(self.command.name);
        let given = self.text(|word| {
            let number = word.parse::<f32>().is_ok();
            if let Some(rest) = word.strip_prefix("vec") {
                format!("new Vector3{rest}")
            } else if number && word.contains('.') {
                format!("{word}f")
            } else {
                word.to_owned()
            }
        });
        let call = format!("me.{name}({given})");
        match self.command.gives {
            Kind::Nothing => call,
            Kind::Number => format!("own.Number = {call}"),
            Kind::Any => format!("own.Number = me.GetNumber({given})"),
            Kind::Flag => format!("own.Number = {call} ? 1 : 0"),
            Kind::Vector if name == "MouseAt" => format!("own.Spot = new Vector3({call}, 0)"),
            Kind::Vector => format!("own.Spot = {call}"),
            Kind::List | Kind::Things => format!("own.Said = string.Join(\", \", {call})"),
            _ => format!("own.Said = {call}"),
        }
    }

    fn rust(&self) -> String {
        let own = RUST.iter().find(|(name, _)| *name == self.command.name);
        let name = match self.command.name {
            "count_of" => "count",
            _ if self.fact => self.command.lua,
            name => name,
        };
        let given = self.text(float);
        let call = match (self.command.name, self.line) {
            ("get", _) => return format!("own.number = number_at(me, {given})"),
            ("set", line) => {
                let value = line.rsplit(' ').next().unwrap_or_default();
                format!("me.put_value({}, \"{value}\")", self.given[0].replace('\'', "\""))
            }
            ("link", _) if self.given.len() == 3 => format!("me.link({given}, 1.0)"),
            ("make", "make 'Spark'") => "me.make(\"Spark\", None)".into(),
            ("make", _) => "me.make(\"Spark\", Some(Vec3::new(1.0, 2.0, 3.0)))".into(),
            ("copy", "copy") => "me.copy(\"\")".into(),
            _ => own.map_or_else(|| format!("me.{name}({given})"), |(_, call)| (*call).into()),
        };
        match self.command.gives {
            Kind::Nothing => call,
            Kind::Number => format!("own.number = {call}"),
            Kind::Flag => format!("own.number = f32::from(u8::from({call}))"),
            Kind::Vector => format!("own.spot = {call}"),
            Kind::List | Kind::Things => format!("own.said = {call}.join(\", \")"),
            _ => format!("own.said = {call}"),
        }
    }
}

fn read(line: &'static str) -> Option<Call<'static>> {
    let mut given: Vec<&str> = Vec::new();
    let (name, mut rest) = line.split_once(' ').unwrap_or((line, ""));
    while !rest.is_empty() {
        let end = if let Some(inner) = rest.strip_prefix('\'') {
            inner.find('\'')? + 2
        } else {
            rest.find(' ').unwrap_or(rest.len())
        };
        given.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    Some(Call {
        command: known::find(name)?,
        line,
        given,
        fact: known::OF_FACTS.contains_key(name),
    })
}

fn property(line: &str) -> Option<[String; 4]> {
    let line = line.strip_prefix("= ")?;
    let (name, value) = line.split_once(' ').unwrap_or((line, ""));
    let (kind, _) = known::property(name)?;
    let (big, words) = (pascal(name), value.replace('\'', "\""));
    let of_rust = match name {
        "x" | "y" | "z" => format!("me.position().{name}"),
        "time" | "delta" | "flat" => format!("me.{name}"),
        _ => format!("me.{name}()"),
    };
    Some(if !value.is_empty() {
        let set = if name == "words" {
            "write".into()
        } else {
            format!("set_{name}")
        };
        let sharp = if value.contains('.') {
            format!("{words}f")
        } else {
            words.clone()
        };
        let given = if kind == Kind::Text {
            words.clone()
        } else {
            float(&words)
        };
        [
            format!("{name} = {words}"),
            format!("self.{name} = {words}"),
            format!("me.{big} = {sharp}"),
            format!("me.{set}({given})"),
        ]
    } else if kind == Kind::Text {
        [
            format!("said = {name}"),
            format!("self.said = self.{name}"),
            format!("own.Said = me.{big}"),
            format!("own.said = {of_rust}"),
        ]
    } else if kind == Kind::Flag {
        [
            format!("if {name} {{ number = 1 }} else {{ number = 0 }}"),
            format!("self.number = self.{name} and 1 or 0"),
            format!("own.Number = me.{big} ? 1 : 0"),
            format!("own.number = f32::from(u8::from({of_rust}))"),
        ]
    } else {
        [
            format!("number = {name}"),
            format!("self.number = self.{name}"),
            format!("own.Number = me.{big}"),
            format!("own.number = {of_rust}"),
        ]
    })
}

fn scripts() -> io::Result<[(&'static str, String); 4]> {
    let mut thrust = String::from(
        "tick = 0\nnumber = 0\nsaid = \"\"\nspot = vec(0, 0, 0)\nwhen copied { tick = 1000 }\nevery step {\n    tick += 1\n",
    );
    let mut lua = String::from(
        "local Lunar = part { tick = 0, number = 0, said = \"\", spot = vec(0, 0, 0) }\nfunction Lunar:copied() self.tick = 1000 end\nfunction Lunar:update()\n    self.tick = self.tick + 1\n",
    );
    let mut sharp = String::from(
        "using Thrust;\n[Part]\npublic partial struct Edgy\n{\n    public float Tick;\n    public float Number;\n    public string Said = \"\";\n    public Vector3 Spot;\n}\npublic static class EdgyScript\n{\n    [Run]\n    public static void Go(ref Edgy own, Entity self, Game game)\n    {\n        var me = game.Me(self);\n        if (me.Copied) own.Tick = 1000;\n        own.Tick++;\n        switch (own.Tick)\n        {\n",
    );
    let mut rust = String::from(
        "use thrust_play::blocks::Me;\nuse thrust_play::prelude::*;\npub struct Geared {\n    pub tick: f32,\n    pub number: f32,\n    pub said: String,\n    pub spot: Vec3,\n}\npart!(Geared { tick: 0.0, number: 0.0, said: String::new(), spot: Vec3::ZERO });\nfn number_at(me: &Me, path: &str) -> f32 {\n    me.data_at(path).and_then(|value| value.as_f64()).unwrap_or_default() as f32\n}\npub fn go(world: &mut World) -> Result<()> {\n    Me::each::<Geared>(world, step)\n}\nfn step(own: &mut Geared, me: &mut Me) {\n    if me.copied { own.tick = 1000.0; }\n    own.tick += 1.0;\n    match own.tick as u32 {\n",
    );
    for (place, line) in given::GIVEN.iter().enumerate() {
        let called = || read(line).map(|call| [call.thrust(), call.lua(), call.sharp(), call.rust()]);
        let all = property(line).or_else(called);
        let all = all.ok_or_else(|| io::Error::other(format!("wrong line: {line}")))?;
        let step = place + 1;
        let _ = writeln!(thrust, "    if tick = {step} {{\n        {}\n    }}", all[0]);
        let _ = writeln!(lua, "    if self.tick == {step} then {} end", all[1]);
        let _ = writeln!(sharp, "            case {step}: {}; break;", all[2]);
        let _ = writeln!(rust, "        {step} => {{ {}; }}", all[3]);
    }
    thrust.push_str("}\n");
    lua.push_str("end\n");
    sharp.push_str("        }\n    }\n}\n");
    rust.push_str("        _ => {}\n    }\n}\n");
    Ok([
        ("told.thrust", thrust),
        ("lunar.lua", lua),
        ("edgy.cs", sharp),
        ("geared.rs", rust),
    ])
}

fn main() -> io::Result<()> {
    let root = Path::new(&env::var("OUT_DIR").unwrap_or_default()).join("project");
    let own = Path::new("project");
    let _ = fs::remove_dir_all(&root);
    for folder in ["scripts", "rules", "minds"] {
        fs::create_dir_all(root.join(folder))?;
        for file in fs::read_dir(own.join(folder))?.flatten() {
            fs::copy(file.path(), root.join(folder).join(file.file_name()))?;
        }
    }
    let scripts = root.join("scripts");
    for (name, text) in self::scripts()? {
        fs::write(scripts.join(name), text)?;
    }
    for (name, line) in COST {
        fs::write(scripts.join(name).with_extension("blocks"), cost_script(line))?;
    }
    let sharp = dotnet::find().is_some();
    if !sharp {
        for file in fs::read_dir(&scripts)?.flatten() {
            let path = file.path();
            let calls = path
                .file_stem()
                .is_some_and(|own| own == "calls_sharp" || own == "lua_sharp");
            if calls || path.extension().is_some_and(|end| end == "cs") {
                fs::remove_file(path)?;
            }
        }
    }
    println!("cargo::rerun-if-changed=given.rs");
    println!("cargo::rerun-if-changed=cost.rs");
    println!("cargo::rerun-if-changed=project");
    println!("cargo::rustc-env=TONGUES_PROJECT={}", root.display());
    println!("cargo::rustc-env=TONGUES_SHARP={sharp}");
    thrust_play_build::scan(&scripts.to_string_lossy())
}
