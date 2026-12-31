use super::brush::Mark;
use super::crowd::{Face, Star, places};
use super::rockets::Rocket;
use super::show::{Billboard, Scene, Show, Spot};
use super::stops::named;

type Digest = (&'static str, f64, usize, f64, f64, f64);

const SEED: u32 = 12_345;
const TOLERANCE: f64 = 0.06;
const OF_THE_REFERENCE: [Digest; 34] = [
    ("Kiritimati", 17.2, 1822, 442_395.5, 132_381.3, 8154.0),
    ("Sydney", 17.2, 1043, 260_373.0, 95759.5, 4976.2),
    ("Tokyo", 17.2, 1715, 420_411.1, 129_065.2, 7717.9),
    ("Mumbai", 17.2, 1359, 330_696.6, 109_597.4, 6265.3),
    ("Dubai", 17.2, 953, 233_282.6, 93080.1, 4609.1),
    ("Istanbul", 17.2, 2353, 571_215.1, 167_169.3, 10321.0),
    ("Helsinki", 17.2, 2530, 612_324.5, 156_172.9, 11042.8),
    ("Paris", 17.2, 1011, 247_365.3, 90006.3, 4845.8),
    ("Berlin", 17.2, 1864, 451_074.6, 139_194.2, 8325.5),
    ("Madrid", 0.5, 202, 44785.5, 34896.5, 1056.7),
    ("Madrid", 2.4, 1016, 239_105.8, 212_393.4, 5042.8),
    ("Madrid", 4.9, 2564, 623_865.8, 210_460.8, 11086.8),
    ("Madrid", 7.9, 2478, 601_078.4, 195_742.9, 10900.3),
    ("Madrid", 10.4, 1772, 440_757.3, 160_587.8, 8016.7),
    ("Madrid", 12.8, 1913, 453_695.1, 167_645.5, 8592.0),
    ("Madrid", 20.8, 1209, 294_610.1, 97126.0, 5735.5),
    ("Madrid", 28.9, 1101, 269_069.6, 90068.2, 5281.9),
    ("Madrid", 30.9, 2343, 555_714.7, 167_833.7, 10253.8),
    ("Madrid", 33.2, 240, 61005.1, 36079.8, 1564.0),
    ("Madrid", 36.0, 300, 76230.2, 41563.5, 1586.4),
    ("Madrid", 42.3, 239, 65048.4, 36004.9, 1563.1),
    ("Madrid", 50.1, 298, 81530.1, 43192.4, 1599.2),
    ("Madrid", 56.9, 278, 72308.1, 38099.4, 1596.5),
    ("Madrid", 58.9, 741, 185_515.1, 105_279.6, 2102.4),
    ("Madrid", 59.7, 206, 50293.5, 47587.6, 498.5),
    ("Rome", 17.2, 2678, 627_089.1, 169_611.4, 11647.0),
    ("Amsterdam", 17.2, 2681, 649_931.7, 192_322.9, 11658.7),
    ("London", 17.2, 1788, 436_294.7, 146_131.5, 8015.6),
    ("Nuuk", 17.2, 2238, 549_504.4, 136_662.1, 9851.9),
    ("Rio", 17.2, 1521, 351_994.8, 108_499.9, 6926.6),
    ("St John's", 17.2, 943, 233_635.3, 91791.2, 4568.2),
    ("New York", 17.2, 1068, 260_424.5, 100_478.1, 5078.2),
    ("Auckland", 17.2, 1383, 329_776.0, 124_623.9, 6363.2),
    ("Bangkok", 17.2, 1364, 330_461.1, 121_632.2, 6286.0),
];

fn face() -> Face {
    let star = |at: usize| Star {
        x: ((at % 8) as f64 - 3.5) / 36.0,
        y: ((at / 8) as f64 - 2.0) / 36.0,
        rocket: Rocket::Gold,
        brightness: 0.31 + at as f64 / 80.0,
    };
    Face { width: 30.0, height: 36.0, stars: (0..40).map(star).collect() }
}

fn spot(x: f64, y: f64, foot: f64) -> Spot {
    Spot { x, y, foot, sign: None, is_mine: false }
}

fn placed(mark: &Mark) -> [f64; 3] {
    match *mark {
        Mark::Glow { at, radius, .. } => [at.0, at.1, radius],
        Mark::Light { at, size, .. } | Mark::Paint { at, size, .. } => [at.0, at.1, size.0],
        Mark::Burst { at, alpha, .. } | Mark::Star { at, alpha, .. } => [at.0, at.1, alpha],
    }
}

#[test]
fn every_moment_has_the_lights_of_the_reference() {
    let lamps = [spot(120.0, 150.0, 210.0), spot(360.0, 140.0, 205.0)];
    let blankets = [
        spot(200.0, 220.0, 220.0),
        spot(300.0, 240.0, 240.0),
        Spot { sign: Some(0.9), ..spot(150.0, 250.0, 250.0) },
        Spot { sign: Some(2.1), is_mine: true, ..spot(330.0, 255.0, 255.0) },
    ];
    let boards = [(20.0, 60.0, 0.4, "picnic_c.png"), (150.0, 70.0, 0.42, "picnic_b.png"), (260.0, 50.0, 0.4, "picnic_a.png")];
    let boards = boards.map(|(x, y, scale, name)| Billboard { x, y, scale, name });
    let mut places = places((1..=13).map(|user| user * 11), SEED);
    for (index, place) in places.iter_mut().enumerate() {
        place.face = (index % 3 != 1).then(face);
    }
    let mut marks = Vec::new();
    for (city, seconds, count, x, y, size) in OF_THE_REFERENCE {
        let mut show = Show::new(&named(city).expect("a city of the show"));
        let scene = Scene { blankets: &blankets, lamps: &lamps, boards: &boards, places: &places, width: 560.0 };
        show.draw(seconds, &scene, &mut marks);
        let sums = marks.iter().map(placed).fold([0.0; 3], |sum, mark| [sum[0] + mark[0], sum[1] + mark[1], sum[2] + mark[2]]);
        assert_eq!(marks.len(), count, "{city} at {seconds}");
        assert!(sums.iter().zip([x, y, size]).all(|(ours, theirs)| (ours - theirs).abs() < TOLERANCE), "{city} at {seconds}: {sums:?}");
    }
}
