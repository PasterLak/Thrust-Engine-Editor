use super::*;
use crate::minds::{Mind, Minds};
use crate::rules::refresh;
use crate::{Name, Rulebook, Thing};
use thrust_core::{EventLog, Random};
use thrust_ecs::World;
use thrust_reflect::Registry;

const ROADS: &str = "road(town, bridge, 2).\nroad(town, ford, 5).\nroad(ford, castle, 5).\nopen(bridge).\nroad_on(bridge, castle, 1).\nway_on(A, B, C) :- road(A, B, C).\nway_on(A, B, C) :- road_on(A, B, C), open(A).\nparent(ada, ben).\nparent(ben, cem).\nodd(a, b, c).\nalone(a).\n";

type Links = Vec<(usize, usize, f32)>;

fn random_links(random: &mut Random, count: usize, links: usize) -> Links {
    let link = |random: &mut Random| {
        let cost = random.index(8) as f32 * 0.5;
        (random.index(count), random.index(count), cost)
    };
    (0..links).map(|_| link(random)).collect()
}

fn drawn(links: &Links) -> Graph {
    let mut graph = Graph::new("test");
    for (from, to, cost) in links {
        graph.link(&format!("n{from}"), &format!("n{to}"), *cost).unwrap();
    }
    graph
}

fn all_pairs(count: usize, links: &Links) -> Vec<Vec<f32>> {
    let mut far = vec![vec![f32::INFINITY; count]; count];
    for (from, to, cost) in links {
        far[*from][*to] = *cost;
    }
    for (place, row) in far.iter_mut().enumerate() {
        row[place] = 0.0;
    }
    for middle in 0..count {
        for from in 0..count {
            for to in 0..count {
                far[from][to] = far[from][to].min(far[from][middle] + far[middle][to]);
            }
        }
    }
    far
}

fn agrees(graph: &mut Graph, links: &Links, count: usize) {
    let far = all_pairs(count, links);
    let is_met = |place: usize| links.iter().any(|link| link.0 == place || link.1 == place);
    for from in (0..count).filter(|place| is_met(*place)) {
        let start = format!("n{from}");
        for to in (0..count).filter(|place| is_met(*place)) {
            let end = format!("n{to}");
            let known = Some(far[from][to]).filter(|cost| cost.is_finite());
            assert_eq!(graph.cost(&start, &end), known, "{start} {end}");
            let way = graph.way(&start, &end);
            assert_eq!(way.is_empty(), known.is_none());
            assert_eq!(graph.step(&start, &end), way.get(1).cloned());
            let Some(known) = known else { continue };
            assert_eq!((&way[0], &way[way.len() - 1]), (&start, &end));
            let sum: f32 = way
                .windows(2)
                .map(|pair| {
                    let mut next = graph.neighbours(&pair[0]).into_iter();
                    next.find(|(name, _)| *name == pair[1]).unwrap().1
                })
                .sum();
            assert_eq!(sum, known);
        }
        let most = 3.0;
        let mut found = graph.reach(&start, most);
        assert!(found.windows(2).all(|pair| pair[0].1 <= pair[1].1));
        found.sort_by(|one, other| one.0.cmp(&other.0));
        let near = (0..count).filter(|to| *to != from && far[from][*to] <= most);
        let mut near: Vec<_> = near.map(|to| (format!("n{to}"), far[from][to])).collect();
        near.sort_by(|one, other| one.0.cmp(&other.0));
        assert_eq!(found, near);
        let ends = ["n1", "n2", "n3"];
        let best = (1..4).map(|to| far[from][to]).fold(f32::INFINITY, f32::min);
        let nearest = graph.nearest(&start, &ends).map(|(_, cost)| cost);
        assert_eq!(nearest, Some(best).filter(|cost| cost.is_finite()));
    }
}

#[test]
fn ways_agree_with_every_pair_worked_out_by_hand() {
    let mut random = Random::new(11);
    for turn in 0..40 {
        let count = 4 + turn % 20;
        let mut links = random_links(&mut random, count, count * (1 + turn % 4));
        let mut last = Links::new();
        for link in links.drain(..) {
            last.retain(|known| (known.0, known.1) != (link.0, link.1));
            last.push(link);
        }
        let mut graph = drawn(&last);
        agrees(&mut graph, &last, count);
        for _ in 0..last.len() / 2 {
            let gone = last.swap_remove(random.index(last.len()));
            assert!(graph.unlink(&format!("n{}", gone.0), &format!("n{}", gone.1)));
        }
        agrees(&mut graph, &last, count);
    }
}

#[test]
fn places_in_space_only_make_it_faster() {
    let mut random = Random::new(5);
    for _ in 0..20 {
        let spots: Vec<_> = (0..40)
            .map(|_| Vec3::new(random.range(0.0, 9.0), random.range(0.0, 9.0), 0.0))
            .collect();
        let mut plain = Graph::new("plain");
        for _ in 0..160 {
            let [from, to] = [random.index(40), random.index(40)];
            let cost = spots[from].distance(spots[to]) * random.range(0.3, 2.0);
            plain.link(&format!("n{from}"), &format!("n{to}"), cost).unwrap();
        }
        let mut bytes = Vec::new();
        plain.encode(&mut bytes);
        let mut spotted = Graph::decode(&mut bytes.as_slice()).unwrap();
        for (place, spot) in spots.iter().enumerate() {
            spotted.put(&format!("n{place}"), *spot).unwrap();
            plain.make("", &format!("n{place}")).unwrap();
        }
        for from in 0..40 {
            for to in 0..40 {
                let [from, to] = [format!("n{from}"), format!("n{to}")];
                assert_eq!(plain.cost(&from, &to), spotted.cost(&from, &to));
            }
        }
        assert!(spotted.cache.0.net.has_scale() && !plain.cache.0.net.has_scale());
    }
}

#[test]
fn the_order_of_making_changes_no_way() {
    let mut random = Random::new(3);
    let mut links = Links::new();
    for from in 0..60 {
        for _ in 0..5 {
            let to = random.index(60);
            links.retain(|known| (known.0, known.1) != (from, to));
            links.push((from, to, random.index(3) as f32));
        }
    }
    let mut first = drawn(&links);
    for _ in 0..5 {
        for place in 0..links.len() {
            let other = random.index(links.len());
            links.swap(place, other);
        }
        let mut other = drawn(&links);
        for from in 0..60 {
            let from = format!("n{from}");
            assert_eq!(first.reach(&from, 4.0), other.reach(&from, 4.0));
            for to in 0..60 {
                let to = format!("n{to}");
                assert_eq!(first.way(&from, &to), other.way(&from, &to));
            }
        }
    }
}

#[test]
fn questions_need_no_more_memory_after_the_first() {
    let mut graph = drawn(&random_links(&mut Random::new(9), 300, 1200));
    let ask = |graph: &mut Graph| {
        for to in 0..300 {
            graph.cost("n1", &format!("n{to}"));
        }
        graph.reach("n1", 100.0);
        graph.cache.0.net.bytes()
    };
    let first = ask(&mut graph);
    assert_eq!(first, ask(&mut graph));
}

#[test]
fn names_are_read_as_rules_read_them_and_odd_costs_are_refused() {
    let mut graph = Graph::new("path");
    graph.link("Red Door", "me", 1.0).unwrap_err();
    graph.link_as("Big Fox", ["Red Door", "me"], 2.5).unwrap();
    graph.link("big_fox", "7", 1.0).unwrap();
    assert_eq!(graph.way("'red_door'", "7"), ["Red Door", "Big Fox", "7"]);
    assert_eq!(graph.cost_as("Red Door", "me", "big fox"), Some(2.5));
    assert_eq!(graph.way("red door", "Red Door"), ["Red Door"]);
    for cost in [-1.0, f32::NAN, f32::INFINITY] {
        assert!(graph.link("a", "b", cost).is_err());
    }
    assert!(!graph.unlink("a", "b") && graph.cost("a", "a").is_none());
    let list =
        serde_json::json!({ "from": [0, 9], "to": [1, 0, 3], "costs": [1.0, 1.0], "names": ["a", "b"] });
    let mut odd = Graph::parse(&list).unwrap();
    assert_eq!(
        (odd.way("a", "b"), odd.links()),
        (vec!["a".into(), "b".into()], 1)
    );
}

fn world() -> (World, Registry, thrust_ecs::Entity) {
    let mut world = World::default();
    crate::begin(&mut world).unwrap();
    let mut registry = Registry::default();
    crate::engine_types(&mut registry);
    let name = Name { text: "Town".into() };
    let own = world.spawn((Thing { id: 1, parent: 0 }, name)).unwrap();
    (world, registry, own)
}

fn events(world: &World) -> String {
    let log = world.resource::<EventLog>().unwrap();
    let texts: Vec<_> = log.since(0).map(|event| event.text.clone()).collect();
    texts.join("\n")
}

#[test]
fn a_relation_is_a_graph_that_follows_the_facts() {
    let (mut world, registry, own) = world();
    refresh(&mut world, &registry, ROADS, 1).unwrap();
    let mut me = crate::blocks::Me::new(&mut world, own, &[], [false; 2]);
    assert_eq!(me.way("way_on", "me", "castle"), ["Town", "bridge", "castle"]);
    assert_eq!(me.way_cost("way_on", "Town", "Castle"), 3.0);
    me.forget("open(bridge)");
    assert_eq!(me.way("way_on", "me", "castle"), ["Town", "ford", "castle"]);
    assert_eq!(me.next_on_way("way_on", "me", "castle"), "ford");
    assert_eq!(me.way_cost("way_on", "castle", "me"), -1.0);
    me.know("open(bridge)");
    assert_eq!(me.way_cost("way_on", "me", "castle"), 3.0);
    assert_eq!(me.reach("way_on", "me", 3.0), ["bridge", "castle"]);
    assert_eq!(me.reach("parent", "ada", 9.0), ["ben", "cem"]);
    assert_eq!(me.way("roof", "a", "b"), Vec::<String>::new());
    assert_eq!(events(&world), "");
    let mut me = crate::blocks::Me::new(&mut world, own, &[], [false; 2]);
    me.link("road", "a", "b", 1.0);
    me.way("odd", "a", "b");
    me.way("alone", "a", "b");
    let told = events(&world);
    for words in [
        "belongs to the rules",
        "a whole number from 0",
        "alone has 1 places",
    ] {
        assert!(told.contains(words), "{told}");
    }
}

#[test]
fn a_relation_is_drawn_again_only_when_it_changed() {
    let (mut world, registry, _) = world();
    refresh(&mut world, &registry, ROADS, 1).unwrap();
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    let drawings = |book: &mut Rulebook| book.graph("way_on").unwrap().unwrap().drawings();
    assert_eq!(drawings(&mut book), 1);
    book.know("happy(ada)").unwrap();
    book.know("parent(cem, dan)").unwrap();
    book.know("open(bridge)").unwrap();
    book.know("open(gate)").unwrap();
    assert_eq!(drawings(&mut book), 1);
    book.forget("open(bridge)").unwrap();
    book.is_true("happy(ada)").unwrap();
    book.know("happy(ben)").unwrap();
    book.is_true("happy(ben)").unwrap();
    assert_eq!(drawings(&mut book), 2);
}

#[test]
fn graphs_are_saved_and_go_back_and_minds_ask_them() {
    let (mut world, registry, own) = world();
    let mut me = crate::blocks::Me::new(&mut world, own, &[], [false; 2]);
    me.link("path", "me", "Old Mill", 2.0);
    me.link("path", "Old Mill", "Gate", 2.0);
    let kind = registry.find_resource("Graphs").unwrap();
    let saved = (kind.pick)(&world, &[]).unwrap();
    let mut bytes = Vec::new();
    world.resource::<Graphs>().unwrap().encode(&mut bytes);
    let mut me = crate::blocks::Me::new(&mut world, own, &[], [false; 2]);
    me.unlink("path", "old mill", "gate");
    assert_eq!(me.way_cost("path", "me", "gate"), -1.0);
    world.insert_resource(Graphs::decode(&mut bytes.as_slice()).unwrap());
    let mut me = crate::blocks::Me::new(&mut world, own, &[], [false; 2]);
    assert_eq!(me.way("path", "me", "gate"), ["Town", "Old Mill", "Gate"]);
    me.link("path", "me", "gate", 1.0);
    assert_eq!(me.way_cost("path", "me", "gate"), 1.0);
    (kind.patch)(&mut world, &saved).unwrap();
    let mind = Mind {
        plan: "walker".into(),
        ..Mind::default()
    };
    world.insert(own, (mind,)).unwrap();
    let mut minds = Minds::default();
    minds.take(&["mind walker { when way_cost(path, me, \"Gate\") = 4 { know(far(gate)) hold } wait 1 }"]);
    refresh(&mut world, &registry, "near_by(gate).", 1).unwrap();
    minds.think(&mut world, &registry).unwrap();
    let known = world.resource_mut::<Rulebook>().unwrap().is_true("far(gate)");
    assert!(known.unwrap(), "{}", events(&world));
}
