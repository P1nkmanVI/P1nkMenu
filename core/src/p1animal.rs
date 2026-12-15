// P1nkMenu, made on worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
//
// Animal mode: after Play as turns you into an animal (or a person), this makes the body behave like it.
// - Birds (and bats) fly like a small plane: Cross / Shift is the throttle, Square / Space pulls the nose
//   up (and takes off), R1 / Ctrl pushes it down (and lands near the ground), the stick banks into turns
//   and pitches; climbing costs speed, diving gains it. The game's own camera stays.
// - Fish and sea mammals swim like a diver in the animal's body: the stick turns and swims on, Cross swims
//   fast, Square rises and R1 dives with the nose following; they stay under the surface and are put back
//   in the nearest water when they end up on land. Alligators, turtles and frogs swim the same way in water
//   and walk on land.
// - One source moves the body: its heading, nose and bank are eased toward the controls and it moves along
//   its nose (the way a heading turns is learned from the body itself), so nothing fights the camera.
// - The punch button (R2 / Circle / mouse) is the animal's own attack, by what it is: a bite (big biters
//   hold on and shake), a snake's strike, a peck, talons, a paw swipe, a headbutt, a sting or a pinch.
//   The body is carried at the closest one in front by its velocity, turning (never tilting) with that
//   attack, and the hit (damage and knock back sized to the animal) lands only when it touches.
// - People run from a big or mid-sized animal that comes near, and everyone around runs when it attacks.
// Native hashes and argument cells are from the native database of the fro-trainer project (MIT), checked
// against hashes this project already uses.

use crate::locate::Game;
use crate::log;
use crate::scriptthread::{PLAYER_PED_ID, native, to_v3, v3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::time::{Duration, Instant};

const GET_CONTROL_NORMAL: u64 = 0xACD8_4A9C_13C3_6472;
const IS_CONTROL_PRESSED: u64 = 0x6A8D_A5B5_0C5D_E432;
const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const SET_ENTITY_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const SET_ENTITY_COORDS_NO_OFFSET: u64 = 0x53E2_5C7A_DC65_CCAE;
const SET_PED_GRAVITY: u64 = 0x4952_69F5_600B_B849;
const SET_ENTITY_HAS_GRAVITY: u64 = 0x5EF7_C058_F312_48D7;
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const IS_ENTITY_IN_WATER: u64 = 0x53BB_98DC_221A_3EDA;
const IS_ENTITY_IN_AIR: u64 = 0xB68D_FF49_7791_C813;
const GET_ENTITY_HEIGHT_ABOVE_GROUND: u64 = 0x5F70_9C16_F2C4_A451;
const GET_WATER_HEIGHT: u64 = 0xD77E_C096_0357_4DC0;
const SET_PED_MAX_TIME_UNDERWATER: u64 = 0xD726_1ADD_945B_D73A;
const SET_PED_MAX_TIME_IN_WATER: u64 = 0xF99D_EEC2_BC37_AE96;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;
const SET_ENTITY_ROTATION: u64 = 0x0121_BBE1_6337_CEB2;
const GET_ENTITY_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
const SET_EVERYONE_IGNORE_PLAYER: u64 = 0x76DA_47AD_CB9C_F589;
const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;
const TASK_FLEE_PED: u64 = 0x9202_8316_02BA_E8A5;
const SET_PED_KEEP_TASK: u64 = 0xF043_FD10_68E2_C789;
const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
// Gives the view back to the game's camera (an earlier build of this mode used its own).
const RENDER_SCRIPT_CAMS: u64 = 0x1B6B_D1B0_CCD7_EE98;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const APPLY_DAMAGE_TO_PED: u64 = 0x29C0_E72B_968E_A831;
const APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS: u64 = 0xACCB_24C8_CE25_8313;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const IS_PED_ARMED: u64 = 0xF5C1_568E_3496_F097;
const IS_WEAPON_VALID: u64 = 0xA30C_CB4C_6C83_8EE9;
const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;
const GET_IS_ANIMAL: u64 = 0x0BAB_99D6_65EF_F0E3;
const GET_IS_BIRD: u64 = 0x9ED3_B656_3CB9_5AB9;

/// Bird species tried as model names (crb_<species>_<kind>_<m|f>_<nn>), with their Portuguese names.
pub const BIRDS: [(&str, &str); 58] = [
    ("pelican", "Pelicano"), ("gull", "Gaivota"), ("seagull", "Gaivota"), ("tern", "Trinta-réis"), ("skimmer", "Talha-mar"),
    ("egret", "Garça"), ("heron", "Garça-real"), ("ibis", "Íbis"), ("spoonbill", "Colhereiro"), ("stork", "Cegonha"),
    ("flamingo", "Flamingo"), ("crane", "Grou"), ("anhinga", "Biguatinga"), ("cormorant", "Biguá"), ("osprey", "Águia-pescadora"),
    ("eagle", "Águia"), ("hawk", "Gavião"), ("kite", "Gavião-tesoura"), ("falcon", "Falcão"), ("vulture", "Urubu"),
    ("buzzard", "Urubu"), ("crow", "Corvo"), ("raven", "Corvo"), ("grackle", "Graúna"), ("blackbird", "Melro"),
    ("pigeon", "Pombo"), ("dove", "Rolinha"), ("cardinal", "Cardeal"), ("bluejay", "Gaio-azul"), ("jay", "Gaio"),
    ("parakeet", "Periquito"), ("parrot", "Papagaio"), ("macaw", "Arara"), ("cockatoo", "Cacatua"), ("duck", "Pato"),
    ("mallard", "Pato-real"), ("goose", "Ganso"), ("coot", "Galeirão"), ("gallinule", "Frango-d'água"), ("owl", "Coruja"),
    ("chicken", "Galinha"), ("hen", "Galinha"), ("rooster", "Galo"), ("turkey", "Peru"), ("peacock", "Pavão"),
    ("hummingbird", "Beija-flor"), ("woodpecker", "Pica-pau"), ("kingfisher", "Martim-pescador"), ("sparrow", "Pardal"), ("starling", "Estorninho"),
    ("swallow", "Andorinha"), ("sandpiper", "Maçarico"), ("killdeer", "Batuíra"), ("frigatebird", "Fragata"), ("booby", "Atobá"),
    ("limpkin", "Carão"), ("roadrunner", "Papa-léguas"), ("chickenhawk", "Gavião"),
];

/// Kinds tried after the species (empty = none), with their Portuguese words.
pub const BIRD_KINDS: [(&str, &str); 58] = [
    ("", ""), ("generic", ""), ("common", "comum"), ("standard", ""), ("american", "americano"), ("northern", "do norte"),
    ("eastern", "do leste"), ("southern", "do sul"), ("florida", "da Flórida"), ("brown", "pardo"), ("white", "branco"), ("black", "preto"),
    ("great", "grande"), ("greatblue", "azul-grande"), ("greatwhite", "branca-grande"), ("littleblue", "azul-pequena"), ("tricolored", "tricolor"),
    ("green", "verde"), ("snowy", "nívea"), ("cattle", "vaqueira"), ("glossy", "preto"), ("roseate", "rosado"), ("wood", "do mato"),
    ("sandhill", "canadense"), ("laughing", "risonha"), ("herring", "prateada"), ("ringbilled", "de bico anelado"), ("royal", "real"),
    ("doublecrested", "de crista dupla"), ("bald", "careca"), ("redtailed", "de cauda vermelha"), ("redshouldered", "de ombro vermelho"),
    ("turkey", "de cabeça vermelha"), ("fish", "pescador"), ("rock", "doméstico"), ("feral", "doméstico"), ("city", "da cidade"),
    ("mourning", "carpideira"), ("collared", "de colar"), ("eurasiancollared", "de colar"), ("boattailed", "de cauda de barco"),
    ("monk", "monge"), ("muscovy", "do mato"), ("barred", "listrada"), ("burrowing", "buraqueira"), ("greathorned", "orelhuda"),
    ("barn", "de igreja"), ("wild", "selvagem"), ("domestic", "doméstico"), ("magnificent", "magnífica"), ("swallowtailed", "tesoura"),
    ("redwinged", "de asa vermelha"), ("house", "doméstico"), ("pileated", "de topete"), ("redbellied", "de barriga vermelha"),
    ("belted", "de cinta"), ("purple", "roxo"), ("blackbellied", "de barriga preta"),
];

/// Mammals tried as model names (crm_<species>_<kind>_<m|f>_<nn>, and a_c_<species>), with their
/// Portuguese names: the data list lacks most land mammals (bears, big cats, dogs...).
pub const MAMMALS: [(&str, &str); 86] = [
    ("bear", "Urso"), ("panther", "Pantera"), ("cougar", "Puma"), ("puma", "Puma"), ("mountainlion", "Leão-da-montanha"),
    ("mtlion", "Leão-da-montanha"), ("bobcat", "Lince-vermelho"), ("lynx", "Lince"), ("tiger", "Tigre"), ("lion", "Leão"),
    ("leopard", "Leopardo"), ("jaguar", "Onça-pintada"), ("cheetah", "Guepardo"), ("hyena", "Hiena"), ("wolf", "Lobo"),
    ("coyote", "Coiote"), ("fox", "Raposa"), ("dog", "Cachorro"), ("chop", "Cachorro Chop"), ("westy", "Terrier"),
    ("cat", "Gato"), ("horse", "Cavalo"), ("pony", "Pônei"), ("donkey", "Burro"), ("mule", "Mula"),
    ("pig", "Porco"), ("hog", "Javali"), ("boar", "Javali"), ("goat", "Cabra"), ("sheep", "Ovelha"),
    ("cow", "Vaca"), ("bull", "Touro"), ("cattle", "Gado"), ("rabbit", "Coelho"), ("hare", "Lebre"),
    ("raccoon", "Guaxinim"), ("opossum", "Gambá"), ("possum", "Gambá"), ("rat", "Rato"), ("mouse", "Camundongo"),
    ("monkey", "Macaco"), ("rhesus", "Macaco rhesus"), ("chimp", "Chimpanzé"), ("chimpanzee", "Chimpanzé"), ("ape", "Macaco"),
    ("gorilla", "Gorila"), ("otter", "Lontra"), ("beaver", "Castor"), ("skunk", "Cangambá"), ("mongoose", "Mangusto"),
    ("deer", "Cervo"), ("elk", "Alce"), ("moose", "Alce"), ("bison", "Bisão"), ("buffalo", "Búfalo"),
    ("seal", "Foca"), ("sealion", "Leão-marinho"), ("mink", "Vison"), ("weasel", "Doninha"), ("ferret", "Furão"),
    ("capybara", "Capivara"), ("kangaroo", "Canguru"), ("llama", "Lhama"), ("alpaca", "Alpaca"), ("camel", "Camelo"),
    ("zebra", "Zebra"), ("giraffe", "Girafa"), ("elephant", "Elefante"), ("rhino", "Rinoceronte"), ("hippo", "Hipopótamo"),
    ("bigfoot", "Pé-grande"), ("sasquatch", "Pé-grande"), ("chupacabra", "Chupa-cabra"), ("squirrel", "Esquilo"), ("armadillo", "Tatu"),
    ("bat", "Morcego"), ("dolphin", "Golfinho"), ("manatee", "Peixe-boi"), ("whale", "Baleia"), ("porpoise", "Boto"),
    ("hedgehog", "Ouriço"), ("porcupine", "Porco-espinho"), ("sloth", "Preguiça"), ("anteater", "Tamanduá"), ("tapir", "Anta"),
    ("pet", "Bicho de estimação"),
];

/// Reptiles and amphibians tried the same way (crr_ / cra_), beyond those in the data list.
pub const REPTILES: [(&str, &str, &str); 24] = [
    ("crr", "lizard", "Lagarto"), ("crr", "gecko", "Lagartixa"), ("crr", "anole", "Anolis"), ("crr", "skink", "Escinco"),
    ("crr", "tegu", "Teiú"), ("crr", "chameleon", "Camaleão"), ("crr", "iguana", "Iguana"), ("crr", "monitor", "Varano"),
    ("crr", "komodo", "Dragão-de-komodo"), ("crr", "snake", "Cobra"), ("crr", "python", "Píton"), ("crr", "boa", "Jiboia"),
    ("crr", "anaconda", "Sucuri"), ("crr", "turtle", "Tartaruga"), ("crr", "tortoise", "Jabuti"), ("crr", "alligator", "Jacaré"),
    ("crr", "crocodile", "Crocodilo"), ("crr", "caiman", "Caimão"), ("crr", "gator", "Jacaré"), ("cra", "frog", "Sapo"),
    ("cra", "toad", "Sapo-cururu"), ("cra", "salamander", "Salamandra"), ("cra", "newt", "Tritão"), ("cra", "axolotl", "Axolote"),
];

/// Kinds tried after a mammal, reptile or amphibian species (empty = none), with their Portuguese words.
pub const OTHER_KINDS: [(&str, &str); 92] = [
    ("", ""), ("generic", ""), ("common", "comum"), ("standard", ""), ("american", "americano"), ("florida", "da Flórida"),
    ("black", "preto"), ("brown", "marrom"), ("gray", "cinza"), ("grey", "cinza"), ("red", "vermelho"), ("white", "branco"),
    ("green", "verde"), ("eastern", "do leste"), ("western", "do oeste"), ("northern", "do norte"), ("southern", "do sul"),
    ("wild", "selvagem"), ("feral", "selvagem"), ("domestic", "doméstico"), ("house", "doméstico"), ("stray", "de rua"),
    ("bengal", "de bengala"), ("african", "africano"), ("asian", "asiático"), ("grizzly", "pardo"), ("polar", "polar"),
    ("mountain", "da montanha"), ("swamp", "do pântano"), ("marsh", "do brejo"), ("key", "das Keys"), ("keys", "das Keys"),
    ("whitetailed", "de cauda branca"), ("whitetail", "de cauda branca"), ("virginia", "da Virgínia"), ("ninebanded", "de nove bandas"),
    ("grayeastern", "cinza do leste"), ("rhesus", "rhesus"), ("capuchin", "prego"), ("spider", "aranha"), ("retriever", "retriever"),
    ("goldenretriever", "golden retriever"), ("labrador", "labrador"), ("shepherd", "pastor"), ("germanshepherd", "pastor-alemão"),
    ("husky", "husky"), ("rottweiler", "rottweiler"), ("pitbull", "pitbull"), ("bulldog", "buldogue"), ("poodle", "poodle"),
    ("pug", "pug"), ("chihuahua", "chihuahua"), ("terrier", "terrier"), ("beagle", "beagle"), ("doberman", "dobermann"),
    ("hound", "sabujo"), ("collie", "collie"), ("boxer", "boxer"), ("mutt", "vira-lata"), ("mixed", "vira-lata"),
    ("tabby", "rajado"), ("siamese", "siamês"), ("persian", "persa"), ("quarter", "quarto-de-milha"), ("quarterhorse", "quarto-de-milha"),
    ("thoroughbred", "puro-sangue"), ("mustang", "mustangue"), ("potbellied", "barrigudo"), ("runaway", "fujão"),
    ("legendary", "lendário"), ("mutated", "mutante"), ("rabid", "raivoso"), ("police", "policial"), ("k9", "policial"),
    ("pet", "de estimação"), ("farm", "da fazenda"), ("agh", "de caça"), ("burmese", "birmanesa"), ("diamondback", "cascavel"),
    ("gopher", "gopher"), ("box", "de caixa"), ("snapping", "aligátor"), ("softshell", "de casco mole"), ("leatherback", "de couro"),
    ("loggerhead", "cabeçuda"), ("bull", "touro"), ("cane", "cururu"), ("tree", "arborícola"), ("leopard", "leopardo"),
    ("nile", "do Nilo"), ("spectacled", "de óculos"), ("dwarf", "anão"),
];

/// A mammal by its model name (crm_..., or a_c_ with a mammal's name).
pub fn is_mammal_name(model: &str) -> bool {
    // a_c_pigeon starts like a pig: a bird name is never a mammal.
    model.starts_with("crm_") || (model.starts_with("a_c_") && !is_bird_name(model) && MAMMALS.iter().any(|b| model.get(4..).is_some_and(|r| r.starts_with(b.0))))
}

pub fn is_bird_name(model: &str) -> bool {
    model.starts_with("crb_") || (model.starts_with("a_c_") && BIRDS.iter().any(|b| model.get(4..).is_some_and(|r| r.starts_with(b.0))))
}

/// How the body you play moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Body {
    Off = 0,
    Person = 1,
    Land = 2,
    Bird = 3,
    Water = 4,
    Amphibian = 5,
}

static BODY: AtomicU8 = AtomicU8::new(0);
static DAMAGE: AtomicU64 = AtomicU64::new(0);
static GAME: Mutex<Option<Game>> = Mutex::new(None);
static SET_UP: AtomicBool = AtomicBool::new(false);
static SAID: AtomicBool = AtomicBool::new(false);

pub(crate) fn body() -> Body {
    match BODY.load(Ordering::Relaxed) {
        1 => Body::Person,
        2 => Body::Land,
        3 => Body::Bird,
        4 => Body::Water,
        5 => Body::Amphibian,
        _ => Body::Off,
    }
}

pub fn animal_active() -> bool {
    matches!(body(), Body::Land | Body::Bird | Body::Water | Body::Amphibian)
}

const BIG_MAMMALS: &[&str] = &["bear", "tiger", "lion", "panther", "cougar", "puma", "jaguar", "leopard", "gorilla", "bison", "buffalo", "rhino", "hippo", "elephant", "bigfoot", "sasquatch", "chupacabra"];
const MID_MAMMALS: &[&str] = &["dog", "wolf", "coyote", "boar", "_hog", "bobcat", "lynx", "chimp", "goat", "horse", "bull", "cow", "hyena", "chop", "cheetah", "kangaroo", "llama", "camel", "moose", "elk", "pig", "donkey", "mule"];
const PAW_MAMMALS: &[&str] = &["bear", "cougar", "panther", "puma", "tiger", "lion", "leopard", "jaguar", "cheetah", "lynx", "bobcat", "gorilla", "chimp", "monkey", "rhesus", "ape_", "bigfoot", "sasquatch", "raccoon", "possum", "_cat", "otter", "sloth", "anteater"];
const RAM_MAMMALS: &[&str] = &["horse", "pony", "donkey", "mule", "goat", "sheep", "bison", "buffalo", "bull", "cow", "elk", "moose", "rhino", "elephant", "llama", "alpaca", "camel", "kangaroo", "zebra", "giraffe", "boar", "_hog", "pig", "tapir"];

/// The body kind and the bite (damage per attack) of a model, from its name.
pub fn classify(model: &str) -> (Body, u32) {
    let has = |w: &[&str]| w.iter().any(|s| model.contains(s));
    // Mammal words only for mammals ("lion" is also in lionfish, "bull" in a bull shark).
    let mammal = is_mammal_name(model);
    let big = has(&["alligator", "crocodile", "caiman", "shark", "orca", "legendary", "mutated", "twohead", "monster", "eagle", "vulture", "komodo", "anaconda"])
        || (mammal && has(BIG_MAMMALS));
    let mid = has(&["deer", "cattle", "monitor", "python", "rattle", "cottonmouth", "coral", "dolphin", "barracuda", "snapping", "manatee", "whale", "frankenfish", "pelican", "heron", "hawk", "osprey", "owl"])
        || (mammal && has(MID_MAMMALS));
    let bite = if big { 160 } else if mid { 70 } else { 25 };
    let kind = if is_bird_name(model) || model.starts_with("crm_bat") {
        Body::Bird
    } else if model.starts_with("crf_") || has(&["dolphin", "whale", "manatee", "orca"]) {
        Body::Water
    } else if has(&["alligator", "crocodile", "caiman", "turtle_snapping", "turtle_softshell", "iguana"]) || model.starts_with("cra_") {
        Body::Amphibian
    } else if model.starts_with("cr") || model.starts_with("a_c_") {
        Body::Land
    } else {
        return (Body::Person, 45);
    };
    (kind, bite)
}

/// How the animal attacks, from what it is: the motion of the lunge, its speed, damage and knock back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Style {
    /// Jaws: rears the head up and snaps it down; big predators hold on and shake (crocodiles roll).
    Bite = 0,
    /// Snakes: coils back and strikes far and fast.
    Strike = 1,
    /// Small birds: pulls the head back and pecks down.
    Peck = 2,
    /// Birds of prey: swoops nose down, then throws the feet forward.
    Talons = 3,
    /// Clawed mammals: winds up to one side and swipes across.
    Paw = 4,
    /// Deer, cattle, sea mammals, billfish, tortoises: head down, charges and tosses.
    Ram = 5,
    /// Jellyfish, rays, lionfish: a slow approach and a whip of the tail.
    Sting = 6,
    /// Crabs: short nips side to side.
    Pinch = 7,
    /// A person (Play as someone else): a shove.
    Punch = 8,
}

static STYLE: AtomicU8 = AtomicU8::new(0);

fn style() -> Style {
    match STYLE.load(Ordering::Relaxed) {
        1 => Style::Strike,
        2 => Style::Peck,
        3 => Style::Talons,
        4 => Style::Paw,
        5 => Style::Ram,
        6 => Style::Sting,
        7 => Style::Pinch,
        8 => Style::Punch,
        _ => Style::Bite,
    }
}

/// The attack of a model, from its name.
pub fn style_of(model: &str, kind: Body) -> Style {
    let has = |w: &[&str]| w.iter().any(|s| model.contains(s));
    let mammal = is_mammal_name(model);
    match kind {
        Body::Person | Body::Off => Style::Punch,
        _ if model.starts_with("crc_") => Style::Pinch,
        _ if mammal && has(PAW_MAMMALS) => Style::Paw,
        _ if mammal && has(RAM_MAMMALS) => Style::Ram,
        _ if has(&["jellyfish", "stingray", "lionfish", "_ray_"]) => Style::Sting,
        _ if has(&["swordfish", "sailfish", "marlin"]) => Style::Ram,
        _ if has(&["snake", "python", "rattle", "cottonmouth", "coral"]) => Style::Strike,
        _ if has(&["deer", "cattle", "manatee", "whale_sperm", "dolphin", "tortoise", "goat", "boar"]) => Style::Ram,
        _ if has(&["armadillo", "squirrel", "raccoon", "bear", "cougar", "panther", "possum"]) => Style::Paw,
        Body::Bird if has(&["eagle", "hawk", "osprey", "owl", "falcon", "kite", "vulture", "buzzard"]) => Style::Talons,
        Body::Bird if !model.contains("bat") => Style::Peck,
        _ => Style::Bite,
    }
}

/// What the attack button does, for the message after Play as.
pub fn attack_verb() -> &'static str {
    use crate::lang::tr;
    match style() {
        Style::Bite => tr("bites"),
        Style::Strike => tr("strikes like a snake"),
        Style::Peck => tr("pecks"),
        Style::Talons => tr("strikes with its talons"),
        Style::Paw => tr("swipes with its paw"),
        Style::Ram => tr("headbutts"),
        Style::Sting => tr("stings"),
        Style::Pinch => tr("pinches"),
        Style::Punch => tr("shoves"),
    }
}

/// Called after Play as made you this model; returns the kind of body. Fish and sea mammals are moved
/// into the nearest water (up to about 150 m) so they can swim at once; birds start in the air.
pub fn start(g: &Game, key: u64) -> Body {
    let model = crate::people::model_name_of(key).unwrap_or_default();
    let (kind, bite) = classify(&model);
    *GAME.lock().unwrap() = Some(*g);
    DAMAGE.store(u64::from(bite), Ordering::Relaxed);
    STYLE.store(style_of(&model, kind) as u8, Ordering::Relaxed);
    SET_UP.store(false, Ordering::Relaxed);
    BODY.store(kind as u8, Ordering::Relaxed);
    *MOVE.lock().unwrap() = Move::default();
    log!("animal: {model} plays as {kind:?}, attack {:?}, damage {bite}", style());
    match kind {
        Body::Water => {
            let r = crate::scriptthread::call(into_water).flatten();
            log!("animal: water for {model}: {r:?}");
        }
        Body::Bird => {
            crate::scriptthread::call(|| {
                let me = me()?;
                let p = to_v3(&native(GET_ENTITY_COORDS, &[me[0], me[1], 0])?);
                let at = v3([p[0], p[1], p[2] + 3.0]);
                native(SET_ENTITY_COORDS_NO_OFFSET, &[me[0], me[1], at[0], at[1], 0, 1, 1, f(-1.0)]);
                let mut m = MOVE.lock().unwrap();
                m.flying = true;
                m.took_off = Some(Instant::now());
                m.pitch = 25.0;
                m.speed = 9.0;
                Some(())
            });
        }
        _ => {}
    }
    kind
}

pub fn stop() {
    BODY.store(Body::Off as u8, Ordering::Relaxed);
}

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn me() -> Option<[u64; 2]> {
    native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]]).filter(|p| p[0] != 0)
}

fn yes(id: u64, args: &[u64]) -> bool {
    native(id, args).is_some_and(|r| r[0] & 0xff != 0)
}

fn float(id: u64, args: &[u64]) -> Option<f32> {
    native(id, args).map(|r| f32::from_bits(r[0] as u32)).filter(|x| x.is_finite())
}

fn action(name: &str) -> u64 {
    u64::from(crate::garage::joaat(name))
}

fn normal(name: &str) -> f32 {
    native(GET_CONTROL_NORMAL, &[0, action(name)]).map_or(0.0, |r| f32::from_bits(r[0] as u32)).clamp(-1.0, 1.0)
}

fn held(name: &str) -> bool {
    yes(IS_CONTROL_PRESSED, &[0, action(name)])
}

fn coords(e: [u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[e[0], e[1], 0]).map(|r| to_v3(&r))
}

/// Water surface height at a point, if there is water there.
fn water_at(p: [f32; 3]) -> Option<f32> {
    let mut out = [0f32; 8];
    let at = v3([p[0], p[1], p[2] + 50.0]);
    let hit = yes(GET_WATER_HEIGHT, &[at[0], at[1], out.as_mut_ptr() as u64]);
    let h = if out[0] != 0.0 { out[0] } else { out[2] };
    (hit && h.is_finite() && h > -500.0).then_some(h)
}

/// Moves you (a fish) 1.5 m under the water nearest to you.
fn into_water() -> Option<String> {
    let me = me()?;
    let p = coords(me)?;
    if yes(IS_ENTITY_IN_WATER, &me) {
        return Some("already in water".into());
    }
    for r in [0.0f32, 15.0, 30.0, 50.0, 75.0, 100.0, 150.0] {
        let steps = if r == 0.0 { 1 } else { 16 };
        for k in 0..steps {
            let a = k as f32 / steps as f32 * std::f32::consts::TAU;
            let q = [p[0] + r * a.cos(), p[1] + r * a.sin(), p[2]];
            if let Some(h) = water_at(q) {
                let at = v3([q[0], q[1], h - 1.5]);
                native(SET_ENTITY_COORDS_NO_OFFSET, &[me[0], me[1], at[0], at[1], 0, 1, 1, f(-1.0)]);
                return Some(format!("moved {r:.0} m into water at height {h:.1}"));
            }
        }
    }
    Some("no water within 150 m".into())
}

/// The TV controller as Windows sees it (WinMM joystick, the way the DualSense script reads it):
/// buttons (bit 0 = button 1: Square, 2 Cross, 3 Circle, 4 Triangle, 5 L1, 6 R1, 7 L2, 8 R2) and the
/// left stick (-1..1, up negative). Every joystick present is read and their buttons merged.
#[derive(Clone, Copy, Default, Debug)]
struct Joy {
    buttons: u32,
    lx: f32,
    ly: f32,
}

fn joystick() -> Joy {
    #[repr(C)]
    #[derive(Default)]
    struct Info {
        size: u32,
        flags: u32,
        x: u32,
        y: u32,
        z: u32,
        r: u32,
        u: u32,
        v: u32,
        buttons: u32,
        button_number: u32,
        pov: u32,
        reserved1: u32,
        reserved2: u32,
    }
    type GetPosEx = unsafe extern "system" fn(u32, *mut Info) -> u32;
    static FOUND: std::sync::OnceLock<Option<GetPosEx>> = std::sync::OnceLock::new();
    let Some(get) = *FOUND.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        let name: Vec<u16> = "winmm.dll".encode_utf16().chain(Some(0)).collect();
        let lib = unsafe { LoadLibraryW(name.as_ptr()) };
        if lib.is_null() {
            return None;
        }
        unsafe { GetProcAddress(lib, c"joyGetPosEx".as_ptr().cast()) }.map(|p| unsafe { std::mem::transmute::<_, GetPosEx>(p) })
    }) else {
        return Joy::default();
    };
    let mut out = Joy::default();
    for id in 0..16 {
        let mut i = Info { size: size_of::<Info>() as u32, flags: 0xff, ..Default::default() };
        if unsafe { get(id, &mut i) } != 0 {
            continue;
        }
        out.buttons |= i.buttons;
        let axis = |a: u32| {
            let v = (a as f32 - 32767.5) / 32767.5;
            // Dead zone, then rescaled and curved: small tilts steer gently, full tilt turns fully.
            let x = ((v.abs() - 0.2) / 0.8).clamp(0.0, 1.0);
            v.signum() * x * (0.4 + 0.6 * x)
        };
        if out.lx == 0.0 && out.ly == 0.0 {
            (out.lx, out.ly) = (axis(i.x), axis(i.y));
        }
    }
    out
}

const BTN_SQUARE: u32 = 1 << 0;
const BTN_CROSS: u32 = 1 << 1;
const BTN_CIRCLE: u32 = 1 << 2;
const BTN_R1: u32 = 1 << 5;
const BTN_R2: u32 = 1 << 7;

/// What the player asks of the body this frame.
#[derive(Clone, Copy, Default)]
struct Input {
    lr: f32,
    ud: f32,
    up: bool,
    down: bool,
    fast: bool,
}

/// Stick and up/down from the game's own controls, the controller (WinMM) and the keyboard.
fn steer() -> Input {
    let key = |vk: u16| if crate::pressed(vk) { 1.0 } else { 0.0 };
    let j = joystick();
    let mut lr = normal("INPUT_MOVE_LR");
    let mut ud = -normal("INPUT_MOVE_UD");
    if lr == 0.0 && ud == 0.0 {
        (lr, ud) = (j.lx, -j.ly);
    }
    if lr == 0.0 && ud == 0.0 {
        lr = key(0x44) - key(0x41);
        ud = key(0x57) - key(0x53);
    }
    Input {
        lr,
        ud,
        // Square / Space rises (and takes off), R1 / Ctrl dives (and lands), Cross / Shift speeds up.
        up: j.buttons & BTN_SQUARE != 0 || crate::pressed(0x20),
        down: j.buttons & BTN_R1 != 0 || crate::pressed(0x11),
        fast: j.buttons & BTN_CROSS != 0 || crate::pressed(0x10),
    }
}

/// The body of the model you play now (read from the game, so it also holds after the core reloads).
/// A person counts only when you play someone else (Play as), never Jason or Lucia themselves. A model
/// the lists do not name still counts when the game says it is an animal (and a bird when it says so).
fn detect() -> Body {
    let g = {
        let mut lock = GAME.lock().unwrap();
        if lock.is_none() {
            *lock = crate::locate::find_game();
        }
        *lock
    };
    let Some(g) = g else { return Body::Off };
    let Ok(e) = crate::game::player_ped(&g) else { return Body::Off };
    let key = crate::outfit::model_of(e);
    let me = me();
    let animal = me.is_some_and(|m| yes(GET_IS_ANIMAL, &m));
    let model = crate::people::model_name_of(key);
    let bird = animal && me.is_some_and(|m| yes(GET_IS_BIRD, &m));
    let (mut kind, bite) = match &model {
        Some(m) => classify(m),
        None if animal => (Body::Land, 70),
        None => return Body::Off,
    };
    if bird && kind == Body::Land {
        kind = Body::Bird;
    }
    if kind == Body::Person && !crate::swap::is_borrowed() {
        return Body::Off;
    }
    DAMAGE.store(u64::from(bite), Ordering::Relaxed);
    STYLE.store(style_of(model.as_deref().unwrap_or(""), kind) as u8, Ordering::Relaxed);
    THREAT.store(threat_of(model.as_deref().unwrap_or(""), kind, bite) as u8, Ordering::Relaxed);
    kind
}

/// How people take the animal they see: they run from a dangerous one, step away from a medium one that
/// comes close, and leave a harmless one alone (only the one it attacks, and those right beside, run).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Threat {
    Harmless = 0,
    Medium = 1,
    Dangerous = 2,
}

static THREAT: AtomicU8 = AtomicU8::new(0);

fn threat() -> Threat {
    match THREAT.load(Ordering::Relaxed) {
        2 => Threat::Dangerous,
        1 => Threat::Medium,
        _ => Threat::Harmless,
    }
}

pub fn threat_of(model: &str, kind: Body, bite: u32) -> Threat {
    let has = |w: &[&str]| w.iter().any(|s| model.contains(s));
    let mammal = is_mammal_name(model);
    match kind {
        Body::Off | Body::Person => Threat::Harmless,
        _ if has(&["rattle", "cottonmouth", "coral", "shark", "alligator", "crocodile", "caiman", "komodo", "anaconda"]) => Threat::Dangerous,
        _ if mammal && has(&["bear", "tiger", "lion", "panther", "cougar", "puma", "jaguar", "leopard", "gorilla", "bigfoot", "sasquatch", "chupacabra", "wolf", "rabid"]) => Threat::Dangerous,
        _ if mammal && has(&["dog", "coyote", "boar", "_hog", "bobcat", "lynx", "chimp", "hyena", "chop", "cheetah", "bull", "rhino", "hippo", "bison", "buffalo", "elephant"]) => Threat::Medium,
        _ if has(&["python", "monitor", "barracuda", "snapping", "frankenfish", "orca", "mutated", "twohead"]) => Threat::Medium,
        _ if bite >= 150 && kind != Body::Bird => Threat::Dangerous,
        _ => Threat::Harmless,
    }
}

/// Movement state of the body between frames.
#[derive(Clone, Copy, Default)]
struct Move {
    flying: bool,
    /// The heading we give the body (degrees): turned by the stick, never by the camera.
    heading: Option<f32>,
    /// Nose up (+) or down (-), in degrees, and the bank of a turn (stick right +).
    pitch: f32,
    bank: f32,
    /// Speed along the nose, m/s.
    speed: f32,
    up_before: bool,
    last: Option<Instant>,
    dry_since: Option<Instant>,
    gravity: Option<bool>,
    took_off: Option<Instant>,
    /// Forward of the body last frame and the heading change given then, to learn which way turns.
    before: Option<([f32; 2], f32)>,
}

static MOVE: Mutex<Move> = Mutex::new(Move {
    flying: false,
    heading: None,
    pitch: 0.0,
    bank: 0.0,
    speed: 0.0,
    up_before: false,
    last: None,
    dry_since: None,
    gravity: None,
    took_off: None,
    before: None,
});

/// Which way a higher heading turns the body, learned from the body itself: +1 counter-clockwise seen
/// from above, -1 clockwise; 0 until seen (counter-clockwise is assumed meanwhile).
static TURN: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(0);

fn turn_sign() -> f32 {
    if TURN.load(Ordering::Relaxed) < 0 { -1.0 } else { 1.0 }
}

/// The body's own forward on the ground plane, as the game shows it.
fn facing(me: [u64; 2]) -> Option<[f32; 2]> {
    let v = to_v3(&native(GET_ENTITY_FORWARD_VECTOR, &me)?);
    let n = v[0].hypot(v[1]);
    (n > 0.3 && n.is_finite()).then(|| [v[0] / n, v[1] / n])
}

/// The heading that faces a direction on the ground plane.
fn heading_of(d: [f32; 2]) -> f32 {
    (-turn_sign() * d[0]).atan2(d[1]).to_degrees()
}

/// Moves `x` toward `to` by at most `step`.
fn toward(x: f32, to: f32, step: f32) -> f32 {
    x + (to - x).clamp(-step, step)
}

/// Every frame on the game's script thread.
pub fn frame() {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut next = NEXT.lock().unwrap();
        if next.is_none_or(|t| Instant::now() >= t) {
            *next = Some(Instant::now() + Duration::from_secs(1));
            let now = detect();
            let was = BODY.swap(now as u8, Ordering::Relaxed);
            if now as u8 != was {
                // The game takes the body you play for a person (it insults, fights or runs from you as one):
                // while you are an animal it leaves you alone, and only this mode makes people react, to
                // the animal they see. Back to yourself, "everyone ignores you" is as the menu has it.
                let animal_now = matches!(now, Body::Land | Body::Bird | Body::Water | Body::Amphibian);
                let animal_before = (2..=5).contains(&was);
                if (animal_now || animal_before)
                    && let Some(me) = me()
                {
                    let ignore = animal_now || crate::toggles::is_on(crate::toggles::IGNORED);
                    native(SET_EVERYONE_IGNORE_PLAYER, &[me[0], me[1], u64::from(ignore)]);
                    if animal_now {
                        log!("animal: people no longer react to you as a person; they see a {:?} animal", threat());
                    } else {
                        log!("animal: back to yourself, people react to you as before");
                    }
                }
                SET_UP.store(false, Ordering::Relaxed);
                SAID.store(false, Ordering::Relaxed);
                let mut m = MOVE.lock().unwrap();
                let keep = m.flying && now == Body::Bird;
                *m = if keep { Move { last: None, before: None, ..*m } } else { Move::default() };
                log!("animal: body is now {now:?}, attack {:?}", style());
            }
        }
    }
    let kind = body();
    if kind == Body::Off {
        chase_off();
        return;
    }
    if crate::menu::is_open() {
        MOVE.lock().unwrap().last = None;
        return;
    }
    let Some(me) = me() else { return };
    if !SET_UP.swap(true, Ordering::Relaxed) {
        static CLEANED: AtomicBool = AtomicBool::new(false);
        if !CLEANED.swap(true, Ordering::Relaxed) {
            native(RENDER_SCRIPT_CAMS, &[0, 1, 300, 1, 0, 0]);
            native(CLEAR_PED_TASKS, &me);
        }
        // Stand the body upright: an earlier build tilted it (nose and roll) while flying and swimming.
        set_rotation(me, 0.0, 0.0, float(GET_ENTITY_HEADING, &me).unwrap_or(0.0));
        native(SET_PED_MAX_TIME_UNDERWATER, &[me[0], me[1], f(100_000.0)]);
        native(SET_PED_MAX_TIME_IN_WATER, &[me[0], me[1], f(100_000.0)]);
    }
    let input = steer();
    let now = Instant::now();
    let mut m = MOVE.lock().unwrap();
    let dt = m.last.map_or(0.016, |t| now.duration_since(t).as_secs_f32()).clamp(0.001, 0.1);
    FRAME_DT.store(dt.to_bits(), Ordering::Relaxed);
    m.last = Some(now);
    let up_edge = input.up && !m.up_before;
    m.up_before = input.up;
    let striking = STRIKE.lock().unwrap().2.is_some();
    match kind {
        _ if striking => {}
        Body::Bird => fly(me, &mut m, input, up_edge, dt, now),
        Body::Water | Body::Amphibian => swim(me, &mut m, input, kind, now),
        _ => set_gravity(me, &mut m, true),
    }
    pose_report(me, kind, &m, striking, now);
    drop(m);
    attack(me, kind, now);
    scare(me, kind, now, false);
    if !SAID.swap(true, Ordering::Relaxed) {
        let j = joystick();
        log!("animal: controls read: stick {:.2} {:.2} (pad {:.2} {:.2}), up {}, down {}, fast {}", input.lr, input.ud, j.lx, j.ly, input.up, input.down, input.fast);
    }
}

/// Every 2 s while the body flies, swims or attacks: how the game really holds it (tilt, heading, in the
/// air), to see in the log what the player sees.
fn pose_report(me: [u64; 2], kind: Body, m: &Move, striking: bool, now: Instant) {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let moving = m.flying || striking || (matches!(kind, Body::Water | Body::Amphibian) && m.speed > 0.5);
    let mut next = NEXT.lock().unwrap();
    if !moving || next.is_some_and(|t| now < t) {
        return;
    }
    *next = Some(now + Duration::from_secs(2));
    let r = native(GET_ENTITY_ROTATION, &[me[0], me[1], 2]).map(|r| to_v3(&r)).unwrap_or([f32::NAN; 3]);
    let height = float(GET_ENTITY_HEIGHT_ABOVE_GROUND, &[me[0], me[1], 1]).unwrap_or(f32::NAN);
    let game_heading = float(GET_ENTITY_HEADING, &me).unwrap_or(f32::NAN);
    let nose = facing(me).map_or(f32::NAN, |d| heading_of(d).rem_euclid(360.0));
    // How fast it really went since the last report (the game may hold back the speed given).
    static WAS: Mutex<Option<([f32; 3], Instant)>> = Mutex::new(None);
    let here = coords(me);
    let real = match (here, WAS.lock().unwrap().replace((here.unwrap_or([0.0; 3]), now))) {
        (Some(a), Some((b, t))) if now.duration_since(t) < Duration::from_secs(4) => {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() / now.duration_since(t).as_secs_f32().max(0.1)
        }
        _ => f32::NAN,
    };
    log!(
        "animal: pose {kind:?}{}: tilt {:.0} / roll {:.0}, yaw {:.0}, heading {game_heading:.0}, nose {nose:.0} (given {:.0}), speed {:.1} (real {real:.1}), climb {:.0}, turn {:.2}, height {height:.1}, in air {}, in water {}",
        if striking { " attacking" } else { "" },
        r[0],
        r[1],
        r[2].rem_euclid(360.0),
        m.heading.unwrap_or(f32::NAN),
        m.speed,
        m.pitch,
        m.bank,
        yes(IS_ENTITY_IN_AIR, &me),
        yes(IS_ENTITY_IN_WATER, &me)
    );
}

fn set_gravity(me: [u64; 2], m: &mut Move, on: bool) {
    if m.gravity != Some(on) {
        native(SET_PED_GRAVITY, &[me[0], me[1], u64::from(on)]);
        native(SET_ENTITY_HAS_GRAVITY, &[me[0], me[1], u64::from(on)]);
        native(SET_PED_CAN_RAGDOLL, &[me[0], me[1], u64::from(on)]);
        m.gravity = Some(on);
    }
}

/// Learns, from how the body really turned last frame, which way a higher heading turns it.
fn learn_turn(m: &Move, now: Option<[f32; 2]>) {
    if let (Some(cur), Some((prev, delta))) = (now, m.before)
        && TURN.load(Ordering::Relaxed) == 0
        && delta.abs() > 0.4
    {
        let cross = prev[0] * cur[1] - prev[1] * cur[0];
        if cross.abs() > 0.003 {
            let s: i8 = if (cross > 0.0) == (delta > 0.0) { 1 } else { -1 };
            TURN.store(s, Ordering::Relaxed);
            log!("animal: a higher heading turns the body {}", if s == 1 { "counter-clockwise" } else { "clockwise" });
        }
    }
}

/// How a body handles when it moves freely (a bird in the air, a swimmer in water).
struct Handling {
    /// Turn rate at full stick (degrees a second) and how fast the turn builds up and settles (full
    /// turns a second): quick, like a jet, but never a snap.
    turn: f32,
    turn_response: f32,
    /// How fast the climb or dive angle follows the controls (degrees a second).
    pitch_rate: f32,
}

const FLIGHT: Handling = Handling { turn: 110.0, turn_response: 6.0, pitch_rate: 120.0 };

/// Turns the body with the stick and moves it along its heading, climbing or diving at the current
/// angle and speed. Only the heading is given to the body: tilting a body the game keeps upright (nose
/// and roll) made it spin crooked and flicker, so the climb and dive are in the movement, not the pose.
fn steer3d(me: [u64; 2], m: &mut Move, h: &Handling, lr: f32, pitch_to: f32, dt: f32) -> [f32; 3] {
    let fwd_now = facing(me);
    learn_turn(m, fwd_now);
    // `bank` holds how much of a full turn is asked now (-1..1), eased toward the stick.
    m.bank = toward(m.bank, lr, h.turn_response * dt);
    m.pitch = toward(m.pitch, pitch_to, h.pitch_rate * dt);
    let delta = -turn_sign() * m.bank * h.turn * dt;
    let heading = (*m.heading.get_or_insert_with(|| float(GET_ENTITY_HEADING, &me).unwrap_or(0.0)) + delta).rem_euclid(360.0);
    m.heading = Some(heading);
    m.before = fwd_now.map(|c| (c, delta));
    native(SET_ENTITY_HEADING, &[me[0], me[1], f(heading)]);
    let r = heading.to_radians();
    let fwd = [-turn_sign() * r.sin(), r.cos()];
    let (cp, sp) = (m.pitch.to_radians().cos(), m.pitch.to_radians().sin());
    let v = [fwd[0] * cp * m.speed, fwd[1] * cp * m.speed, sp * m.speed];
    native(SET_ENTITY_VELOCITY, &{
        let v = v3(v);
        [me[0], me[1], v[0], v[1]]
    });
    v
}
/// Birds fly like a jet at a bird's speed: X is the throttle, the stick turns (left / right) and points the
/// flight down (forward) or up (back), Square climbs hard (and takes off from the ground), R1 dives hard (and
/// lands near the ground). Climbing costs speed and diving gains it; with no throttle the bird glides at its
/// cruise speed.
fn fly(me: [u64; 2], m: &mut Move, input: Input, up_edge: bool, dt: f32, now: Instant) {
    if !m.flying {
        set_gravity(me, m, true);
        if up_edge {
            m.flying = true;
            m.took_off = Some(now);
            m.heading = None;
            m.pitch = 25.0;
            m.speed = 9.0;
            log!("animal: bird takes off");
        }
        return;
    }
    let since = m.took_off.map_or(Duration::MAX, |t| now.duration_since(t));
    let height = float(GET_ENTITY_HEIGHT_ABOVE_GROUND, &[me[0], me[1], 1]).unwrap_or(10.0);
    let wet = yes(IS_ENTITY_IN_WATER, &me);
    if since > Duration::from_millis(1500) && (wet || (input.down && height < 1.8)) {
        m.flying = false;
        m.speed = 0.0;
        m.pitch = 0.0;
        m.bank = 0.0;
        set_rotation(me, 0.0, 0.0, m.heading.unwrap_or(0.0));
        set_gravity(me, m, true);
        log!("animal: bird lands ({}, {height:.1} m above the ground)", if wet { "on water" } else { "ground" });
        return;
    }
    set_gravity(me, m, false);
    let lifting = since < Duration::from_millis(900);
    let mut pitch_to = if input.up || lifting {
        32.0
    } else if input.down {
        -45.0
    } else {
        -input.ud * 45.0
    };
    // Never into the ground: near it the nose levels out.
    if height < 2.5 && pitch_to < 0.0 && !input.down {
        pitch_to = pitch_to * (height / 2.5).max(0.0);
    }
    let throttle = if input.fast { 26.0 } else { 11.0 };
    let gravity = -m.pitch.to_radians().sin() * 9.8 * 0.7;
    let drag = (throttle - m.speed) * 0.8;
    m.speed = (m.speed + (gravity + drag) * dt).clamp(4.0, 38.0);
    steer3d(me, m, &FLIGHT, input.lr, pitch_to, dt);
}

/// Fish, sea mammals and amphibians in water swim like a diver in the animal's body: the stick swims
/// toward where the camera looks, X swims fast, Square rises and R1 dives.
/// Fish stay under the surface and go back to the nearest water after 3 s on land; amphibians walk on land
/// and float up when left alone in water.
fn swim(me: [u64; 2], m: &mut Move, input: Input, kind: Body, now: Instant) {
    if !yes(IS_ENTITY_IN_WATER, &me) {
        chase_off();
        set_gravity(me, m, true);
        if m.speed != 0.0 || m.pitch != 0.0 {
            set_rotation(me, 0.0, 0.0, m.heading.unwrap_or(0.0));
        }
        m.speed = 0.0;
        m.pitch = 0.0;
        m.bank = 0.0;
        m.heading = None;
        m.before = None;
        if kind == Body::Water {
            let since = *m.dry_since.get_or_insert(now);
            if now.duration_since(since) > Duration::from_secs(3) && !yes(IS_ENTITY_IN_AIR, &me) {
                m.dry_since = None;
                let r = into_water();
                log!("animal: fish on land, back to water: {r:?}");
            }
        }
        return;
    }
    m.dry_since = None;
    // The game swims the body itself, with its own animation: it is only told where to swim.
    set_gravity(me, m, true);
    let Some(p) = coords(me) else { return };
    // Like the character's dive: the stick swims toward where the camera looks (forward, back, to the
    // sides), the camera's pitch takes it down or up, X swims fast, Square rises and R1 dives.
    let cam = native(GET_GAMEPLAY_CAM_ROT, &[2]).map(|r| to_v3(&r)).unwrap_or([0.0; 3]);
    chase_cam(p, cam);
    let (fwd, right) = cam_axes(cam);
    let (lr, ud) = (input.lr, input.ud);
    let push = lr.hypot(ud).min(1.0);
    let dir = (push > 0.15).then(|| {
        let d = [fwd[0] * ud + right[0] * lr, fwd[1] * ud + right[1] * lr];
        let n = d[0].hypot(d[1]).max(0.001);
        [d[0] / n, d[1] / n]
    });
    let rise = if input.up { 1.0 } else if input.down { -1.0 } else { 0.0 };
    m.speed = if input.fast { 3.0 } else { 1.0 + push };
    swim_to(me, p, kind, dir, rise, cam[0] * ud.max(0.0), input.fast, now);
}

/// Swimming by the game's own movement: a point a few metres ahead where the controls point, given
/// again as the controls change and as the body nears it (so it never stops on the way). Which order
/// the game follows in water is learned: "go to the point" first, "go straight to the point" if the body
/// does not get closer with the first.
struct SwimOrder {
    to: [f32; 3],
    dir: [f32; 2],
    rise: f32,
    fast: bool,
    at: Instant,
    from: f32,
    checked: bool,
}

static SWIM: Mutex<Option<SwimOrder>> = Mutex::new(None);
/// 0: "go to the point" (any means), 1: "go straight to the point".
static SWIM_WAY: AtomicU8 = AtomicU8::new(0);

const TASK_GO_TO_COORD_ANY_MEANS: u64 = 0x8705_C177_A43B_B734;
const TASK_GO_STRAIGHT_TO_COORD: u64 = 0xB0E1_9074_2894_A84B;

#[allow(clippy::too_many_arguments)]
fn swim_to(me: [u64; 2], p: [f32; 3], kind: Body, dir: Option<[f32; 2]>, rise: f32, look: f32, fast: bool, now: Instant) {
    let mut order = SWIM.lock().unwrap();
    let Some(d) = dir.or_else(|| (rise != 0.0).then(|| facing(me).unwrap_or([0.0, 1.0]))) else {
        // Stick let go: the game stops the body by itself once the order is dropped.
        if order.take().is_some() {
            native(CLEAR_PED_TASKS, &[me[0], me[1], 0, 0]);
        }
        return;
    };
    let ahead = if fast { 14.0 } else { 9.0 } * if dir.is_some() { 1.0 } else { 0.3 };
    let mut dz = ahead * look.clamp(-60.0, 60.0).to_radians().sin() + rise * 5.0;
    if let Some(surface) = water_at(p) {
        let top = surface - if kind == Body::Water { 0.8 } else { 0.2 };
        dz = dz.min(top - p[2]);
    }
    let to = [p[0] + d[0] * ahead, p[1] + d[1] * ahead, p[2] + dz];
    let dist = |q: [f32; 3]| ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
    // Learn the order the game follows: after 1.2 s the body must be closer to the point it was given.
    let mut recheck = false;
    if let Some(o) = order.as_mut()
        && !o.checked
        && now.duration_since(o.at) > Duration::from_millis(1200)
    {
        o.checked = true;
        let gone = o.from - dist(o.to);
        if gone < 0.6 && SWIM_WAY.load(Ordering::Relaxed) == 0 {
            SWIM_WAY.store(1, Ordering::Relaxed);
            log!("animal: in water the body does not follow \"go to the point\" ({gone:.1} m in 1.2 s): \"go straight\" from now on");
            o.at = now - Duration::from_secs(10);
            recheck = true;
        } else {
            log!("animal: swimming by the game's own movement works ({gone:.1} m in 1.2 s, way {})", SWIM_WAY.load(Ordering::Relaxed));
        }
    }
    let renew = match order.as_ref() {
        None => true,
        Some(o) => {
            let turned = o.dir[0] * d[0] + o.dir[1] * d[1] < 0.97;
            turned || o.fast != fast || (o.rise - rise).abs() > 0.1 || dist(o.to) < ahead * 0.5 || now.duration_since(o.at) > Duration::from_millis(1500)
        }
    };
    if !renew {
        return;
    }
    let speed = if fast { 3.0 } else { 2.0 };
    let v = v3(to);
    if SWIM_WAY.load(Ordering::Relaxed) == 0 {
        native(TASK_GO_TO_COORD_ANY_MEANS, &[me[0], me[1], v[0], v[1], f(speed), 0, 0, 0, 0, f(0.0)]);
    } else {
        native(TASK_GO_STRAIGHT_TO_COORD, &[me[0], me[1], f(to[0]), f(to[1]), f(to[2]), f(speed), 0xFFFF_FFFF, 0, 0, f(40000.0), f(0.5), 0]);
    }
    let keep_check = !recheck && order.as_ref().is_some_and(|o| o.checked);
    *order = Some(SwimOrder { to, dir: d, rise, fast, at: now, from: dist(to), checked: keep_check });
}
/// Carries the body a step along `v` (m/s) this frame, and gives it that speed too so the game's own
/// motion goes the same way between frames.
fn step_to(me: [u64; 2], p: [f32; 3], v: [f32; 3], dt: f32) {
    if v.iter().all(|x| x.abs() < 0.05) {
        return;
    }
    let at = v3([p[0] + v[0] * dt, p[1] + v[1] * dt, p[2] + v[2] * dt]);
    native(SET_ENTITY_COORDS_NO_OFFSET, &[me[0], me[1], at[0], at[1], 0, 1, 1, f(-1.0)]);
    let w = v3(v);
    native(SET_ENTITY_VELOCITY, &[me[0], me[1], w[0], w[1]]);
}

/// Which way a rotation's yaw turns the body, learned from the body: +1 when it faces (sin, cos) of the
/// yaw (as the camera does), -1 the other way; 0 until seen sideways.
static YAW_SIGN: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(0);
static FACED: Mutex<Option<([f32; 2], i8)>> = Mutex::new(None);

/// Turns the body to face a direction on the ground, upright (the game keeps its heading but takes a
/// rotation). Learns the way the yaw turns from how the body really faces after the first sideways turns.
fn face(me: [u64; 2], d: [f32; 2]) {
    let mut sign = YAW_SIGN.load(Ordering::Relaxed);
    let mut last = FACED.lock().unwrap();
    if sign == 0
        && let (Some((was, tried)), Some(now)) = (*last, facing(me))
        && was[0].abs() > 0.6
        && (was[0] - d[0]).abs() + (was[1] - d[1]).abs() < 0.2
    {
        let dot = now[0] * was[0] + now[1] * was[1];
        if dot > 0.7 {
            YAW_SIGN.store(tried, Ordering::Relaxed);
            sign = tried;
            log!("animal: the body faces the way of a yaw like the camera ({})", if tried > 0 { "same" } else { "mirrored" });
        } else if dot < -0.3 {
            YAW_SIGN.store(-tried, Ordering::Relaxed);
            sign = -tried;
            log!("animal: the body faces the way of a yaw like the camera ({})", if tried < 0 { "same" } else { "mirrored" });
        }
    }
    let s: i8 = if sign == 0 { 1 } else { sign };
    *last = Some((d, s));
    let yaw = (f32::from(s) * d[0]).atan2(d[1]).to_degrees();
    set_rotation(me, 0.0, 0.0, yaw);
}
/// The camera's ground axes (forward, right) from its rotation, the way the menu's free camera moves.
fn cam_axes(cam: [f32; 3]) -> ([f32; 2], [f32; 2]) {
    let yaw = cam[2].to_radians();
    let fwd = [yaw.sin(), yaw.cos()];
    (fwd, [fwd[1], -fwd[0]])
}

const CREATE_CAMERA: u64 = 0x15B9_93B9_A832_0786;
const DEFAULT_SCRIPTED_CAMERA: u64 = 0x0192_86A9;
const SET_CAM_ACTIVE: u64 = 0x9EC7_FF37_78D6_A435;
const SET_CAM_COORD: u64 = 0x611B_6219_0611_82BE;
const SET_CAM_ROT: u64 = 0xF528_78E6_9C20_597E;
const DESTROY_CAM: u64 = 0x2802_AEBA_B198_1F49;

/// The camera that follows a swimmer closely (the game's own keeps far behind under water): behind the
/// body at a distance by its size, turned with the right stick as the game's camera is.
static CHASE: AtomicU64 = AtomicU64::new(0);

fn chase_cam(p: [f32; 3], rot: [f32; 3]) {
    if crate::menu::is_open() {
        return;
    }
    let mut cam = CHASE.load(Ordering::Relaxed);
    if cam == 0 {
        cam = native(CREATE_CAMERA, &[DEFAULT_SCRIPTED_CAMERA, 0]).map_or(0, |r| r[0] & 0xffff_ffff);
        if cam == 0 || cam == 0xffff_ffff {
            return;
        }
        CHASE.store(cam, Ordering::Relaxed);
        native(SET_CAM_ACTIVE, &[cam, 1]);
        native(RENDER_SCRIPT_CAMS, &[1, 1, 400, 1, 0, 0]);
        log!("animal: close camera under water on");
    }
    let dmg = DAMAGE.load(Ordering::Relaxed);
    let dist = if dmg >= 150 { 5.5 } else if dmg >= 70 { 4.2 } else { 3.0 };
    let pitch = rot[0].clamp(-70.0, 60.0).to_radians();
    let yaw = rot[2].to_radians();
    let f3 = [yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin()];
    let at = [p[0] - f3[0] * dist, p[1] - f3[1] * dist, p[2] + 0.5 - f3[2] * dist];
    let v = v3(at);
    native(SET_CAM_COORD, &[cam, v[0], v[1], 0]);
    let r = v3([rot[0].clamp(-70.0, 60.0), 0.0, rot[2]]);
    native(SET_CAM_ROT, &[cam, r[0], r[1], 2, 0]);
}

/// Gives the view back to the game's camera (out of the water, back to yourself).
fn chase_off() {
    let cam = CHASE.swap(0, Ordering::Relaxed);
    if cam != 0 {
        native(RENDER_SCRIPT_CAMS, &[0, 1, 400, 1, 0, 0]);
        native(SET_CAM_ACTIVE, &[cam, 0]);
        native(DESTROY_CAM, &[cam, 0]);
        log!("animal: close camera off");
    }
}
/// One attack in progress: the lunge carries the body to the target with the motion of its kind of
/// attack, the hit lands on arrival when it touches, then the body recovers (big biters hold on and shake).
#[derive(Clone, Copy)]
struct Strike {
    style: Style,
    target: Option<[u64; 2]>,
    start: Instant,
    hp0: u32,
    from: [f32; 3],
    to: [f32; 3],
    lunge: Duration,
    recover: Duration,
    hop: f32,
    heading: f32,
    contact: f32,
    /// In water or in the air: the lunge follows the target up and down too.
    free: bool,
    /// The bite caught the target: the body stays on it while it shakes.
    holding: bool,
    /// Lunge speed (m/s), for moving by velocity in the air and in water.
    speed: f32,
    /// In water, the highest a fish may go (just under the surface): the lunge never leaves the water.
    ceiling: Option<f32>,
    /// Started in water: the body is carried and turned by rotation (the game holds speed and heading).
    wet: bool,
    done: bool,
}

static STRIKE: Mutex<(bool, Option<Instant>, Option<Strike>)> = Mutex::new((false, None, None));

/// How close (between body centres) the jaws, beak, claws or head reach, by the animal's size.
fn contact(kind: Body, style: Style, dmg: u64) -> f32 {
    match (kind, style, dmg) {
        (Body::Person, _, _) => 1.0,
        (_, Style::Peck | Style::Talons, _) => 0.9,
        (_, Style::Strike, _) => 1.2,
        (_, _, 150..) => 2.1,
        (_, _, 70..) => 1.5,
        _ => 0.9,
    }
}

/// Lunge speed (m/s), damage factor, knock back and recovery of a kind of attack.
fn strike_numbers(style: Style, dmg: u64) -> (f32, f32, f32, Duration) {
    let size_push = if dmg >= 150 { 7.0 } else if dmg >= 70 { 4.0 } else { 1.5 };
    let ms = Duration::from_millis;
    match style {
        Style::Bite => (if dmg >= 150 { 13.0 } else { 10.0 }, 1.0, size_push, ms(if dmg >= 150 { 650 } else { 300 })),
        Style::Strike => (17.0, 1.0, 1.5, ms(380)),
        Style::Peck => (8.0, 0.6, 0.8, ms(180)),
        Style::Talons => (15.0, 1.2, 3.0, ms(380)),
        Style::Paw => (9.0, 0.9, size_push.max(3.0), ms(320)),
        Style::Ram => (12.0, 1.1, size_push * 1.8 + 3.0, ms(420)),
        Style::Sting => (6.0, 0.8, 1.0, ms(350)),
        Style::Pinch => (5.0, 0.5, 0.5, ms(260)),
        Style::Punch => (7.0, 1.0, 2.0, ms(250)),
    }
}

/// How far the body swings to the side during a lunge (`u` from 0 to 1), in degrees. Only the heading
/// moves: tilting the body (nose up or down, roll) bent it into the ground and made it flicker, on land,
/// in the air and in water alike, so the motion of each attack is in its speed, path and swing.
fn lunge_swing(style: Style, u: f32) -> f32 {
    let seg = |a: f32, b: f32, x: f32| a + (b - a) * x.clamp(0.0, 1.0);
    match style {
        // Winds up to one side, swipes across.
        Style::Paw => if u < 0.5 { seg(0.0, -32.0, u * 2.0) } else { seg(-32.0, 40.0, u * 2.0 - 1.0) },
        // Comes on, then whips the tail round.
        Style::Sting => if u < 0.5 { 0.0 } else { seg(0.0, 65.0, u * 2.0 - 1.0) },
        // Quick nips left and right.
        Style::Pinch => (u * std::f32::consts::TAU * 2.0).sin() * 16.0,
        // A small jerk of the head as it snaps.
        Style::Bite | Style::Peck => if u > 0.75 { ((u - 0.75) * 4.0 * std::f32::consts::PI).sin() * 8.0 } else { 0.0 },
        _ => 0.0,
    }
}

/// The swing while recovering (`r` from 0 to 1) from where the lunge ended.
fn recover_swing(s: &Strike, r: f32) -> f32 {
    let back = 1.0 - r;
    if s.holding {
        // Holds on and shakes the prey side to side.
        return (r * std::f32::consts::PI * 7.0).sin() * 16.0 * back;
    }
    lunge_swing(s.style, 1.0) * back
}

/// The attack button (R2 / Circle / left mouse): the body turns to the closest one in front and lunges at
/// it with the motion of its kind (bite, strike, peck, talons, paw, headbutt, sting, pinch); the hit lands
/// only when the body touches it.
fn attack(me: [u64; 2], kind: Body, now: Instant) {
    let pad = crate::hotkey::pad_buttons() & (crate::hotkey::PAD_RT | crate::hotkey::PAD_B) != 0;
    let mouse = crate::pressed(0x01);
    let names = ["INPUT_MELEE_ATTACK_LIGHT", "INPUT_MELEE_ATTACK_HEAVY", "INPUT_MELEE_ATTACK_ALTERNATE", "INPUT_ATTACK", "INPUT_ATTACK2"];
    let game = names.iter().any(|n| held(n));
    let joy = joystick().buttons & (BTN_CIRCLE | BTN_R2) != 0;
    let pressed = game || pad || mouse || joy;
    let mut st = STRIKE.lock().unwrap();
    if let Some(s) = st.2.as_mut() {
        follow_through(me, kind, s, now);
        if now.duration_since(s.start) >= s.lunge + s.recover {
            let s = *s;
            st.2 = None;
            let mut m = MOVE.lock().unwrap();
            m.heading = Some(s.heading);
            native(SET_ENTITY_HEADING, &[me[0], me[1], f(s.heading)]);
        }
    }
    let edge = pressed && !st.0;
    st.0 = pressed;
    if !edge || st.1.is_some_and(|t| now < t) || st.2.is_some() {
        return;
    }
    if kind == Body::Person && yes(IS_PED_ARMED, &[me[0], me[1], 7]) {
        return log!("animal: you hold a weapon; the game's own attack is used");
    }
    let style = style();
    let dmg = DAMAGE.load(Ordering::Relaxed);
    let (speed, _, _, recover) = strike_numbers(style, dmg);
    let flying = MOVE.lock().unwrap().flying;
    let reach = match kind {
        Body::Bird if flying => 14.0,
        Body::Water | Body::Amphibian => 7.0,
        Body::Bird => 4.0,
        Body::Person => 3.0,
        _ if style == Style::Strike => 4.0,
        _ => 6.0,
    };
    let Some(p) = coords(me) else { return };
    let body_fwd = facing(me).unwrap_or([0.0, 1.0]);
    let in_water = yes(IS_ENTITY_IN_WATER, &me);
    let free = in_water || flying;
    let target = pick_target(me, reach, body_fwd, if flying { 30.0 } else { 5.0 });
    let close = contact(kind, style, dmg);
    // Where the lunge ends: just short of the target, or a short way ahead when nobody is near.
    let (dir, travel) = match target.and_then(|(_, t)| coords(t)) {
        Some(q) => {
            let d3 = [q[0] - p[0], q[1] - p[1], if free { q[2] - p[2] } else { 0.0 }];
            let len = (d3[0] * d3[0] + d3[1] * d3[1] + d3[2] * d3[2]).sqrt().max(0.01);
            (d3.map(|x| x / len), (len - close).max(0.0))
        }
        None => ([body_fwd[0], body_fwd[1], 0.0], close.max(1.0)),
    };
    let ceiling = if kind == Body::Water && in_water { water_at(p).map(|s| s - 0.5) } else { None };
    let mut to = [p[0] + dir[0] * travel, p[1] + dir[1] * travel, p[2] + dir[2] * travel];
    if let Some(c) = ceiling {
        to[2] = to[2].min(c);
    }
    let lunge = Duration::from_secs_f32((travel / speed).clamp(0.16, 0.9));
    let hop = match (kind, style) {
        _ if free => 0.0,
        (_, Style::Strike | Style::Ram | Style::Sting | Style::Pinch) => 0.0,
        (Body::Land, _) => 0.4,
        (Body::Amphibian, _) => 0.15,
        _ => 0.0,
    };
    let heading = heading_of([dir[0], dir[1]]);
    let hp0 = target.and_then(|(_, t)| native(GET_ENTITY_HEALTH, &t)).map_or(0, |r| r[0] as u32);
    match target {
        Some((d, _)) => log!("animal: {style:?} at a target {d:.1} m away: lunge {travel:.1} m in {} ms", lunge.as_millis()),
        None => log!("animal: {style:?} at the air (nobody within {reach} m)"),
    }
    if in_water && SWIM.lock().unwrap().take().is_some() {
        native(CLEAR_PED_TASKS, &[me[0], me[1], 0, 0]);
    }
    st.1 = Some(now + lunge + recover + Duration::from_millis(80));
    st.2 = Some(Strike { style, target: target.map(|t| t.1), start: now, hp0, from: p, to, lunge, recover, hop, heading, contact: close, free, holding: false, speed, ceiling, wet: in_water, done: false });
    drop(st);
    // A bite at the air frightens nobody.
    if target.is_some() {
        scare(me, kind, now, true);
    }
}

/// Tilts the body (pitch nose up +, roll, in degrees) keeping it facing `heading`.
fn set_rotation(me: [u64; 2], pitch: f32, roll: f32, heading: f32) {
    let r = v3([pitch, roll, heading]);
    native(SET_ENTITY_ROTATION, &[me[0], me[1], r[0], r[1], 2, 1]);
}

/// The closest living ped in front of the body within `reach` (or the closest around when nobody is in
/// front) and no more than `up_down` above or below; never your own body or a story character.
fn pick_target(me: [u64; 2], reach: f32, fwd: [f32; 2], up_down: f32) -> Option<(f32, [u64; 2])> {
    let g = (*GAME.lock().unwrap())?;
    let me_e = crate::game::player_ped(&g).ok()?;
    let p = crate::game::world_position(me_e)?;
    let (mut front, mut any): (Option<(f32, [u64; 2])>, Option<(f32, [u64; 2])>) = (None, None);
    for e in crate::people::peds_near(&g, me_e, p, reach.max(up_down)) {
        let Some(q) = crate::game::world_position(e) else { continue };
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let d = dx.hypot(dy).max(0.01);
        if d > reach || (q[2] - p[2]).abs() > up_down {
            continue;
        }
        let h = crate::scriptthread::handle_of(g.base, e);
        if h[0] == 0 || h == me || !yes(DOES_ENTITY_EXIST, &h) || yes(IS_PED_DEAD_OR_DYING, &[h[0], h[1], 1]) || crate::swap::protected(h) {
            continue;
        }
        if (dx * fwd[0] + dy * fwd[1]) / d >= 0.3 && front.is_none_or(|b| d < b.0) {
            front = Some((d, h));
        }
        if any.is_none_or(|b| d < b.0) {
            any = Some((d, h));
        }
    }
    front.or(any)
}

/// Each frame of an attack: carries the body along the lunge (following the target as it moves) in the
/// motion of its kind of attack, lands the hit on arrival if the body touches the target, then recovers.
/// The body is moved by its velocity (over the ground on land, freely in the air and in water) and only
/// turned, never tilted or placed (that bent it into the ground, spun it crooked and made it flicker),
/// and a fish never leaves the water.
fn follow_through(me: [u64; 2], kind: Body, s: &mut Strike, now: Instant) {
    let t_in = now.duration_since(s.start);
    let target_at = s.target.filter(|t| yes(DOES_ENTITY_EXIST, t)).and_then(coords);
    let cap = |mut p: [f32; 3]| {
        if let Some(c) = s.ceiling {
            p[2] = p[2].min(c);
        }
        p
    };
    if t_in < s.lunge {
        // The target keeps moving (people run): the lunge ends just short of where it is now.
        if let Some(q) = target_at {
            let d3 = [q[0] - s.from[0], q[1] - s.from[1], if s.free { q[2] - s.from[2] } else { 0.0 }];
            let len = (d3[0] * d3[0] + d3[1] * d3[1] + d3[2] * d3[2]).sqrt().max(0.01);
            let travel = (len - s.contact).max(0.0);
            s.to = cap(std::array::from_fn(|i| s.from[i] + d3[i] / len * travel));
            s.heading = heading_of([d3[0], d3[1]]);
        }
        let u = t_in.as_secs_f32() / s.lunge.as_secs_f32();
        let e = 1.0 - (1.0 - u) * (1.0 - u);
        let at: [f32; 3] = std::array::from_fn(|i| s.from[i] + (s.to[i] - s.from[i]) * e);
        if s.free {
            push_toward(me, cap(at), 10.0, s.speed * 1.6);
            if s.wet {
                let d = [s.to[0] - s.from[0], s.to[1] - s.from[1]];
                let n = d[0].hypot(d[1]);
                if n > 0.3 {
                    face(me, [d[0] / n, d[1] / n]);
                }
                return;
            }
        } else {
            // On land: along the ground by velocity (the game keeps the feet on it); a pounce rises a
            // little in the first half and falls back in the second.
            let up = if s.hop > 0.0 { if u < 0.5 { s.hop * 4.0 / s.lunge.as_secs_f32().max(0.2) } else { -3.0 } } else { -1.0 };
            push_ground(me, at, 10.0, s.speed * 1.6, up);
        }
        native(SET_ENTITY_HEADING, &[me[0], me[1], f(s.heading + lunge_swing(s.style, u))]);
        return;
    }
    if !s.done {
        s.done = true;
        s.holding = hit(me, kind, s, target_at, t_in);
        stop_moving(me);
    }
    let r = ((t_in - s.lunge).as_secs_f32() / s.recover.as_secs_f32()).min(1.0);
    // Holding on: the body stays at the prey's side while it shakes it.
    if s.holding
        && let (Some(q), Some(a)) = (target_at, coords(me))
    {
        let d = [a[0] - q[0], a[1] - q[1]];
        let n = d[0].hypot(d[1]).max(0.01);
        let at = cap([q[0] + d[0] / n * s.contact, q[1] + d[1] / n * s.contact, if s.free { q[2] } else { a[2] }]);
        s.heading = heading_of([-d[0], -d[1]]);
        if s.free {
            push_toward(me, at, 8.0, 12.0);
        } else {
            push_ground(me, at, 8.0, 12.0, -1.0);
        }
    }
    native(SET_ENTITY_HEADING, &[me[0], me[1], f(s.heading + recover_swing(s, r))]);
}

/// Moves the body over the ground toward a point by its velocity (`gain` per second of the distance, at
/// most `max` m/s across), with `up` m/s up (negative: down, so it stays on the ground).
fn push_ground(me: [u64; 2], at: [f32; 3], gain: f32, max: f32, up: f32) {
    let Some(a) = coords(me) else { return };
    let mut v = [(at[0] - a[0]) * gain, (at[1] - a[1]) * gain];
    let n = v[0].hypot(v[1]);
    if n > max {
        v = v.map(|x| x / n * max);
    }
    let v = v3([v[0], v[1], up]);
    native(SET_ENTITY_VELOCITY, &[me[0], me[1], v[0], v[1]]);
}

/// The length of the last frame (seconds).
static FRAME_DT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn frame_dt() -> f32 {
    match f32::from_bits(FRAME_DT.load(Ordering::Relaxed)) {
        x if x > 0.0 && x.is_finite() => x,
        _ => 0.016,
    }
}

/// Moves the body toward a point by its velocity (`gain` per second of the distance, at most `max` m/s).
fn push_toward(me: [u64; 2], at: [f32; 3], gain: f32, max: f32) {
    let Some(a) = coords(me) else { return };
    let mut v: [f32; 3] = std::array::from_fn(|i| (at[i] - a[i]) * gain);
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n > max {
        v = v.map(|x| x / n * max);
    }
    // In water the game holds a given speed back: carry the body there instead.
    if yes(IS_ENTITY_IN_WATER, &me) {
        return step_to(me, a, v, frame_dt());
    }
    let v = v3(v);
    native(SET_ENTITY_VELOCITY, &[me[0], me[1], v[0], v[1]]);
}

fn stop_moving(me: [u64; 2]) {
    let v = v3([0.0; 3]);
    native(SET_ENTITY_VELOCITY, &[me[0], me[1], v[0], v[1]]);
}
/// Lands the hit when the body touches the target; returns whether a big biter caught it and holds on.
fn hit(me: [u64; 2], kind: Body, s: &Strike, target_at: Option<[f32; 3]>, t_in: Duration) -> bool {
    let (Some(t), Some(b), Some(a)) = (s.target, target_at, coords(me)) else { return false };
    let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2) * 0.25).sqrt();
    if d > s.contact + 0.8 {
        log!("animal: {:?} missed: target {d:.1} m away on arrival (reach {:.1} m)", s.style, s.contact);
        return false;
    }
    let hp = native(GET_ENTITY_HEALTH, &t).map_or(0, |r| r[0] as u32);
    if hp < s.hp0 {
        log!("animal: the game's own attack hit ({} -> {hp}) at {d:.1} m", s.hp0);
        return false;
    }
    let base = DAMAGE.load(Ordering::Relaxed);
    let (_, factor, push, _) = strike_numbers(s.style, base);
    let dmg = ((base as f32) * factor).round().max(1.0) as u64;
    let weapon = if kind == Body::Person { "weapon_unarmed" } else { "weapon_animal" };
    let mut w = u64::from(crate::garage::joaat(weapon));
    if !yes(IS_WEAPON_VALID, &[w]) {
        w = u64::from(crate::garage::joaat("weapon_unarmed"));
    }
    native(APPLY_DAMAGE_TO_PED, &[t[0], t[1], dmg, 0, me[0], me[1], 1, w]);
    let holding = s.style == Style::Bite && base >= 150;
    if !holding {
        let n = (b[0] - a[0]).hypot(b[1] - a[1]).max(0.01);
        native(SET_PED_CAN_RAGDOLL, &[t[0], t[1], 1]);
        let up = if s.style == Style::Ram { 0.6 } else { 0.3 };
        let v = v3([(b[0] - a[0]) / n * push, (b[1] - a[1]) / n * push, push * up]);
        native(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS, &[t[0], t[1], 1, v[0], v[1], 0, 0, 1, 0]);
    }
    let after = native(GET_ENTITY_HEALTH, &t).map_or(0, |r| r[0] as u32);
    log!("animal: {kind:?} {:?} lands at {d:.1} m after {} ms, damage {dmg}, health {} -> {after}{}", s.style, t_in.as_millis(), s.hp0, if holding { ", holds on" } else { "" });
    holding
}

/// People who fled from you, and when (so each is told once every few seconds).
static FLED: Mutex<Vec<([u64; 2], Instant)>> = Mutex::new(Vec::new());

/// People react to the animal they see, not to a person: those near a dangerous one (alligator, shark,
/// bear, big cat, rattlesnake...) run from it, a medium one (dog, boar, bull...) only when it comes very
/// close; a harmless one (bird, deer, fish, turtle...) is left alone. When it bites someone, the people
/// around run as far as it is dangerous: a sparrow's peck moves only those right beside it.
fn scare(me: [u64; 2], kind: Body, now: Instant, attacked: bool) {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    if !matches!(kind, Body::Land | Body::Water | Body::Amphibian | Body::Bird) {
        return;
    }
    // In water, only those in or by the water see it.
    let radius = match (threat(), attacked) {
        (Threat::Dangerous, true) => 25.0,
        (Threat::Dangerous, false) => if kind == Body::Water { 8.0 } else { 14.0 },
        (Threat::Medium, true) => 12.0,
        (Threat::Medium, false) => 4.0,
        (Threat::Harmless, true) => 3.0,
        (Threat::Harmless, false) => return,
    };
    {
        let mut next = NEXT.lock().unwrap();
        if !attacked && next.is_some_and(|t| now < t) {
            return;
        }
        *next = Some(now + Duration::from_secs(1));
    }
    let Some(g) = *GAME.lock().unwrap() else { return };
    let Ok(me_e) = crate::game::player_ped(&g) else { return };
    let Some(p) = crate::game::world_position(me_e) else { return };
    let mut fled = FLED.lock().unwrap();
    fled.retain(|(_, t)| now.duration_since(*t) < Duration::from_secs(8));
    let mut n = 0;
    for e in crate::people::peds_near(&g, me_e, p, radius).into_iter().take(24) {
        let h = crate::scriptthread::handle_of(g.base, e);
        if h[0] == 0 || h == me || fled.iter().any(|f| f.0 == h) {
            continue;
        }
        if !yes(DOES_ENTITY_EXIST, &h) || yes(IS_PED_DEAD_OR_DYING, &[h[0], h[1], 1]) || !yes(IS_PED_HUMAN, &h) || crate::swap::protected(h) {
            continue;
        }
        native(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &[h[0], h[1], 0]);
        native(TASK_FLEE_PED, &[h[0], h[1], me[0], me[1], 5, 0]);
        native(SET_PED_KEEP_TASK, &[h[0], h[1], 1]);
        fled.push((h, now));
        n += 1;
    }
    if n > 0 {
        log!("animal: {n} people run from you ({}, {radius:.0} m)", if attacked { "attack" } else { "too close" });
    }
}
