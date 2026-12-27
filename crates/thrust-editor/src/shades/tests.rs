use super::graph::{Graph, setting_name};
use super::kinds::{KINDS, OUTPUT, OWN, Wants, find};
use super::{code, painted, start, wrapped};
use thrust_play::shade::Shade;

const HAND: &str = include_str!("../../../../templates/shaders/shield.glsl");

fn chain(ids: &[&str]) -> (Graph, Vec<u32>) {
    let mut graph = Graph::default();
    let ids: Vec<u32> = ids
        .iter()
        .filter_map(|id| Some(graph.add(find(id)?, [0.0; 2])))
        .collect();
    (graph, ids)
}

#[test]
fn every_start_becomes_a_shader_and_is_read_back_the_same() {
    for name in ["nodes", "wall", "magma", "hologram"] {
        let graph = start(name);
        let text = painted(&graph);
        let shade = Shade::read(&text).unwrap();
        assert!(shade.source.contains("dressSurface"), "{name}");
        assert!(!shade.source.contains("//graph"), "{name}");
        let (back, same) = Graph::read(&text).unwrap();
        assert!(same, "{name}");
        assert_eq!(back.nodes.len(), graph.nodes.len());
        assert_eq!(back.wires.len(), graph.wires.len());
        assert_eq!(painted(&back), text, "{name}");
    }
}

#[test]
fn a_change_by_hand_is_noticed() {
    let text = painted(&start("wall"));
    let changed = text.replacen("dress.color = ", "dress.color = 0.5 * ", 1);
    assert_ne!(text, changed);
    assert!(!Graph::read(&changed).unwrap().1);
}

#[test]
fn wires_never_make_a_loop() {
    let (mut graph, ids) = chain(&["math", "math", "math"]);
    assert!(graph.connect((ids[0], 0), (ids[1], 0)));
    assert!(graph.connect((ids[1], 0), (ids[2], 0)));
    assert!(!graph.connect((ids[2], 0), (ids[0], 0)));
    assert!(!graph.connect((ids[0], 0), (ids[0], 1)));
    assert_eq!(graph.order(), ids);
}

#[test]
fn taking_a_node_out_keeps_the_wire() {
    let (mut graph, ids) = chain(&["noise", "math", OUTPUT]);
    graph.connect((ids[0], 0), (ids[1], 0));
    graph.connect((ids[1], 0), (ids[2], 1));
    graph.dissolve(ids[1]);
    assert_eq!(graph.source(ids[2], 1), Some((ids[0], 0)));
    graph.remove(&[ids[2]]);
    assert!(graph.output().is_some());
}

#[test]
fn settings_become_uniforms_with_safe_names() {
    assert_eq!(setting_name("My Speed!", Wants::Number), "my_speed");
    assert_eq!(setting_name("tint", Wants::Color), "tint_color");
    assert_eq!(setting_name("2nd", Wants::Number), "value_2nd");
    assert_eq!(setting_name("xy", Wants::Number), "xy_value");
    assert_eq!(setting_name("time", Wants::Number), "time_value");
    assert_eq!(setting_name("mix", Wants::Number), "mix_value");
    let (mut graph, ids) = chain(&["number", OUTPUT]);
    graph.connect((ids[0], 0), (ids[1], 1));
    graph.node_mut(ids[0]).unwrap().name = "wear".into();
    let text = code::build(&graph);
    assert!(text.starts_with("uniform float wear = 1.0;"));
    assert!(
        text.contains("dress.roughness = clamp(wear, 0.02, 1.0);"),
        "{text}"
    );
}

#[test]
fn only_what_is_used_gets_into_the_code() {
    let (mut graph, ids) = chain(&["noise", "cells", OUTPUT]);
    graph.connect((ids[0], 0), (ids[2], 1));
    let text = code::build(&graph);
    assert!(text.contains("cloudAt"));
    assert!(!text.contains("cellAt"));
    let seen = code::preview(&graph).source;
    assert!(seen.contains("cellAt"));
}

#[test]
fn a_node_that_is_off_lets_the_value_through() {
    let (mut graph, ids) = chain(&["noise", "math", OUTPUT]);
    graph.connect((ids[0], 0), (ids[1], 1));
    graph.connect((ids[1], 0), (ids[2], 1));
    graph.node_mut(ids[1]).unwrap().off = true;
    let text = code::build(&graph);
    assert!(
        text.contains(&format!("n{}_value = n{}_value;", ids[1], ids[0])),
        "{text}"
    );
}

#[test]
fn a_shader_written_by_hand_becomes_nodes() {
    let graph = wrapped(HAND).unwrap();
    let text = painted(&graph);
    let shade = Shade::read(&text).unwrap();
    let mut names: Vec<_> = shade.dials.iter().map(|dial| dial.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["rim_color", "size", "speed"]);
    assert_eq!(code::build(&graph).matches("void dressSurface").count(), 1);
    assert!(wrapped("float nothing;").is_none());
}

#[test]
fn copies_get_their_own_names_and_wires() {
    let (mut graph, ids) = chain(&["number", "math"]);
    graph.connect((ids[0], 0), (ids[1], 0));
    graph.node_mut(ids[0]).unwrap().name = "wear".into();
    let part = graph.part(&ids);
    let new = graph.insert(&part, [10.0, 0.0]);
    assert_eq!(graph.node(new[0]).unwrap().name, "wear2");
    assert_eq!(graph.source(new[1], 0), Some((new[0], 0)));
}

#[test]
fn every_word_of_every_node_is_known() {
    let mut lost = Vec::new();
    let mut want = |key: String| {
        if crate::words::find(crate::words::Language::Russian, &key).is_none() && !lost.contains(&key) {
            lost.push(key);
        }
    };
    for kind in KINDS {
        want(format!("shade.{}", kind.id));
        want(format!("shade.{}.tip", kind.id));
        let ends = kind.ins.iter().map(|input| input.name);
        for name in ends.chain(kind.outs.iter().map(|out| out.name)) {
            want(format!("sock.{name}"));
        }
        for (name, _) in kind.picks {
            want(format!("pick.{name}"));
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}

#[test]
fn every_node_and_choice_fills_its_places() {
    for kind in KINDS.iter().filter(|kind| kind.id != OUTPUT) {
        for pick in 0..kind.picks.len().max(1) {
            let mut graph = Graph::default();
            let id = graph.add(kind, [0.0; 2]);
            graph.node_mut(id).unwrap().pick = pick;
            let output = graph.add(find(OUTPUT).unwrap(), [0.0; 2]);
            for out in 0..kind.outs.len() {
                graph.connect((id, out), (output, 0));
                let text = code::build(&graph);
                assert!(
                    !text.contains('{') || !text.contains("{0}"),
                    "{}: {text}",
                    kind.id
                );
                assert_eq!(
                    text.matches('(').count(),
                    text.matches(')').count(),
                    "{}",
                    kind.id
                );
                assert!(text.contains("dress.color = "), "{}", kind.id);
            }
            if kind.id == OWN {
                assert!(code::build(&graph).contains(&format!("own{id}(")));
            }
        }
    }
}

#[test]
fn a_shader_with_every_node_is_written_down_for_a_look() {
    let Some(folder) = std::env::var_os("THRUST_EVERY_NODE") else {
        return;
    };
    for name in crate::project::DRAWN {
        let file = std::path::Path::new(&folder).join(format!("{name}.txt"));
        std::fs::write(file, painted(&start(name))).unwrap();
    }
    for (index, kinds) in KINDS.chunks(14).enumerate() {
        let mut graph = Graph::default();
        let output = graph.add(find(OUTPUT).unwrap(), [2000.0, 0.0]);
        let mut last = None;
        let kinds = kinds.iter().filter(|kind| ![OUTPUT, "whole"].contains(&kind.id));
        for (row, kind) in kinds.enumerate() {
            for pick in 0..kind.picks.len().max(1) {
                let id = graph.add(kind, [pick as f32 * 200.0, row as f32 * 340.0]);
                graph.node_mut(id).unwrap().pick = pick;
                for out in 0..kind.outs.len() {
                    let mix = graph.add(find("vectors").unwrap(), [2300.0, 0.0]);
                    graph.connect((id, out), (mix, 0));
                    if let Some(last) = last {
                        graph.connect((last, 0), (mix, 1));
                    }
                    last = Some(mix);
                }
            }
        }
        graph.connect((last.unwrap(), 0), (output, 0));
        let file = std::path::Path::new(&folder).join(format!("every{index}.glsl"));
        std::fs::write(file, painted(&graph)).unwrap();
    }
}
