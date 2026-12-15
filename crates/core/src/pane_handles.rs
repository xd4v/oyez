//! A terminal pane's handle (decisions.md §6 Space, `mockups/oyez-pane-names.html`): four letters
//! made up to be said and typed (`tamo`, `rizu`), what you and an agent call a pane by. Consonant,
//! vowel, consonant, vowel, from letters read alike in English and French; never a word of
//! English, nor a rude one of another language; in a space, two letters apart from every other.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::space::PaneId;
use crate::task::TaskId;

/// Consonants English and French readers say alike: no `c q x y h j w`, each read differently
/// from one language to the next.
const CONSONANTS: &[u8; 14] = b"bdfgklmnprstvz";
const VOWELS: &[u8; 5] = b"aeiou";
/// Every handle there could be: 14 x 5 x 14 x 5.
const COUNT: usize = 4900;

/// The combinations never given: those in macOS's dictionary (`/usr/share/dict/words`: `bake`,
/// `node`, every rude one), then rude words of French, Spanish, Italian and Portuguese.
const SKIPPED: &str = "
baba babe babi babu bade baga bago baka bake baku bala bale bali balu bana bane bani bara bare
bari baru base bate baze bego bela bema bena bene beni beno benu bere beri besa beta bibi bide
biga bike bile bilo bine bini bino biri bite biti bito boba bobo bode bodo boga bogo boke bola
bole bolo boma bone boni bora bore boro bose bota bote boza bozo buba bube bubo buda bufo bugi
buna bure buri buro bute dada dade dado dadu dago dale dali dama dame dana dane dani dare dari
dasi data date dave daza daze debi dedo degu dele deme demi dene depa dere desi deva dido dika
dike dilo dime dine dire disa dita dite diva dive dobe dode dodo doge doke doko dola dole doli
dome done dopa dope dora dori dosa dose dote doto dove doze dude duke duma dune dupe dura dure
duro faba fade fage fake fama fame fana fare faro fate faze feme feru fide fido fife fifo figa
fike file filo fine fire fise five fogo fole fono fora fore fugu fume fuse fute fuze gabe gabi
gade gage gala gale gali game gane gapa gape gapo gara gare garo gata gate gave gaze gazi gena
gene genu geta gibe gigi gila gilo giro give gobi gobo gode gogo gola goli golo goma gona gone
gora gore gote gove gude gufa gugu gula gule gulo guna guru guti guze kadu kafa kago kagu kaka
kaki kala kale kali kalo kame kana kapa kari karo kasa kate kava kavi kazi kele keno kepi keta
keto ketu kibe kike kiki kiku kilo kina kino kipe kiri kite kiva kivu kobi kobu koda koko koku
kola koli kolo kome komi kona kopi kora kore kori koso kota koto kozo kuba kudu kuge kuki kuku
kula kuli kuri kusa lade lake lalo lama lame lana lane lari lasa lasi lata late lava lave laze
leda lede lena lene leno lepa lete leto levi levo lida lide lido life lifo like lila lile lima
lime limo limu lina line lino lipa lira lire lisa lise lite live liza lobe lobo lode loge logo
loka loke lola lolo loma lone lope lora lore lori loro lose lota lote love luba lube ludo luge
luke lula lulu luna lune lupe lura lure luri lute maba mabi made madi mado maga mage magi make
maki mako maku mala male mali malo mamo mana mane mani mano mapo mara mare mari maro maru masa
masu mate maza maze mede mela mele memo menu mere mero mesa mese meso meta mete mide mike miki
mila mile milo mima mime mimi mina mine mino mira mire miro mise mite mitu mode mogo moke moki
moko mola mole mome momo mona mone mono mope mora more moro mose mote move muga mule mura mure
musa muse muta mute muzo nabu naga nake nako nama name nana nane napa nape napu nasi nate nave
naze nazi nema nepa neri nese nete neti neve nevo nide nidi nife nile nina nine nipa nito node
nodi nolo noma nome nona none nope nora nori nose nosu note nova novo nozi nuba nuda nude nuke
numa nupe paba paga page paki pala pale pali pane pani papa pape para pare pari pasi pata pate
pato patu pave pavo peba peda pede pedo pega pele pelu pene pepo peri peru pesa peso pete peto
pika pike piki pile pili pima pina pine pino pipa pipe pipi piro pise piso pita pito pize pogo
poke pole polo pome pomo pone pope popo pore pose pote pudu puka puke puku pule puli pulu puma
pume puna puno pupa pure puru puta pute rabi rada rafe raga rage rake raki raku rale rama rame
rami rana rane rani rape rare rasa rase rata rate rave ravi raze rede redo reki remi renu reve
ribe ride rife rifi rile rima rime rimu rine ripa ripe rise rita rite riva rive robe rode roka
roke rola role rome rone rope rori rosa rose rota rote roto rove rube rude ruga rule rune rupa
ruru rusa ruse ruta saba sabe sade sado safe safi saga sage sago saka sake saki sale same sane
sapa sapo sara sare sari sasa sate save seba sega sego sele seme semi sera sere seri sero seta
sida side sidi sife sika sike sile silo sima sime sina sine sipe sire sise sisi sita site siva
size soda sofa soga soka soke sola sole soli solo soma some sope sora sore sori soso sufi sugi
suku sula sulu sumo sune supa supe sura sure susi susu suto sutu tabu tade take taku tala tale
tali tama tame tana tane tano tapa tape tapu tara tare tari taro tasu tate tatu tave tebu teda
tele teli tema tera teri teta tete tide tige tiki tile time timo tina tine tino tipe tire tite
titi tiza toba tobe toda tode tofu toga toke toko tole tolu toma tome tone tope topi topo tora
tore toro toru tote toto toze tuba tube tufa tuke tula tule tulu tume tuna tune tuno tunu tupi
turi tute tutu tuza vade vage vale vali vane vara vare vari vasa vase vasu veda vega vela velo
vera veri veta veto viga vila vile vili vina vine vino vira vire visa vise vita viti viva vive
vole vota vote zati zebu zeke zemi zenu zero zeta zipa zira zizi zobi zobo zogo zone zulu zuni
zuza
";

/// Steps through every handle once whatever the start: each prime to 4,900 (2, 5 and 7 are its
/// factors).
const STEPS: [usize; 8] = [11, 13, 17, 19, 23, 29, 31, 37];

/// A handle for a new pane, `seed` choosing among those `taken` leaves: one two letters apart
/// from each, else, in a space too crowded for that, one not taken. The same seed and `taken`
/// give the same handle.
pub fn pick(taken: &[&str], seed: u64) -> String {
    let mixed = mix(seed);
    let (start, step) = (mixed as usize % COUNT, STEPS[(mixed >> 32) as usize % STEPS.len()]);
    let order = || (0..COUNT).map(move |i| (start + i * step) % COUNT).filter(|at| !is_skipped(*at)).map(handle);
    order()
        .find(|h| taken.iter().all(|t| apart(h, t) >= 2))
        .or_else(|| order().find(|h| !taken.contains(&h.as_str())))
        .unwrap_or_else(|| handle(start))
}

/// Whether `word` is a handle: four letters of the alphabets above, consonant first.
pub fn is_handle(word: &str) -> bool {
    index(word).is_some()
}

/// A seed's bits spread over all 64 (SplitMix64's finish), so seeds one apart start far apart.
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The pane `named` names among `task`'s: by its handle (`fabu`), or its address in the task
/// (`fix-auth/fabu`, `core/fix-auth/fabu`); refused in words an agent acts on, naming the panes
/// there are, or saying another task's are not reached.
pub fn find(named: &str, task: &TaskId, handles: &BTreeMap<PaneId, String>) -> Result<PaneId, String> {
    let named = named.trim().to_lowercase();
    let (written, handle) =
        named.rsplit_once('/').map_or((None, named.as_str()), |(task, handle)| (Some(task), handle));
    // Its task as written: whole, its board before it, or without the board its id carries.
    let id = task.as_str().to_lowercase();
    let ours = |written: &str| {
        let id = id.as_str();
        written == id || written.ends_with(&format!("/{id}")) || id.ends_with(&format!("/{written}"))
    };
    if let Some(other) = written.filter(|written| !ours(written)) {
        return Err(format!("{named} is a pane of task {other}: an agent reaches only its own task's panes"));
    }
    let found = handles.iter().find(|(_, given)| given.as_str() == handle).map(|(pane, _)| *pane);
    found.ok_or_else(|| {
        let there: Vec<&str> = handles.values().map(String::as_str).collect();
        format!("no pane {handle} in {task}: its panes are {}", there.join(", "))
    })
}

/// What a pane is for, shown beside its handle in grey: the name given it (⌘R, an agent's
/// `name`), else the program running in it, else its agent's (`claude` for one shell integration
/// does not see); nothing when it runs nothing.
pub fn what_for(name: Option<&str>, running: Option<&str>, agent: Option<&str>) -> Option<String> {
    what_for_whole(name, running.and_then(program), agent)
}

/// What a pane is for as an agent is told it: as `what_for`, a command whole (`cargo test
/// --workspace`).
pub fn what_for_whole(name: Option<&str>, running: Option<&str>, agent: Option<&str>) -> Option<String> {
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    name.or(running).or(agent).map(String::from)
}

/// The program a command line runs: its first word, its folder dropped, the variables set before
/// it skipped (`CLAUDE_CONFIG_DIR=… claude --resume 5f1c` runs `claude`).
pub fn program(line: &str) -> Option<&str> {
    let word = line.split_whitespace().find(|word| !word.contains('='))?;
    Some(word.rsplit('/').next().unwrap_or(word))
}

/// The handle at `index` of every one there could be.
fn handle(index: usize) -> String {
    let (first, rest) = (index / 350, index % 350);
    let (second, rest) = (rest / 70, rest % 70);
    let (third, fourth) = (rest / 5, rest % 5);
    [CONSONANTS[first], VOWELS[second], CONSONANTS[third], VOWELS[fourth]].iter().map(|b| *b as char).collect()
}

/// Where `word` is among every handle there could be, if it is one.
fn index(word: &str) -> Option<usize> {
    let [a, b, c, d] = <[u8; 4]>::try_from(word.as_bytes()).ok()?;
    let at = |letters: &[u8], letter: u8| letters.iter().position(|l| *l == letter);
    Some(at(CONSONANTS, a)? * 350 + at(VOWELS, b)? * 70 + at(CONSONANTS, c)? * 5 + at(VOWELS, d)?)
}

/// Whether the handle at `index` is never given.
fn is_skipped(index: usize) -> bool {
    static SKIPPED_AT: OnceLock<Vec<bool>> = OnceLock::new();
    SKIPPED_AT.get_or_init(|| {
        let mut at = vec![false; COUNT];
        for word in SKIPPED.split_ascii_whitespace() {
            if let Some(index) = self::index(word) {
                at[index] = true;
            }
        }
        at
    })[index]
}

/// How many letters two words differ by, a letter more or less counting as one.
fn apart(one: &str, other: &str) -> usize {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    one.iter().zip(other).filter(|(a, b)| a != b).count() + one.len().abs_diff(other.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every() -> impl Iterator<Item = String> {
        (0..COUNT).map(handle)
    }

    #[test]
    fn a_pane_is_found_by_its_handle_or_its_address_in_its_task() {
        let task = TaskId::parse("fix-auth").unwrap();
        let handles: BTreeMap<PaneId, String> = [(PaneId(0), "tamo".into()), (PaneId(3), "fabu".into())].into();
        for named in ["fabu", " Fabu ", "fix-auth/fabu", "core/fix-auth/fabu"] {
            assert_eq!(find(named, &task, &handles), Ok(PaneId(3)), "{named}");
        }
        let unknown = find("rizu", &task, &handles).unwrap_err();
        assert!(unknown.contains("no pane rizu") && unknown.contains("tamo, fabu"), "{unknown}");
        let other = find("drag-cards/fabu", &task, &handles).unwrap_err();
        assert!(other.contains("drag-cards") && other.contains("only"), "{other}");
        // An id on several boards is written with its board (`infra/readme`), and read so.
        let qualified = TaskId::parse("infra/README").unwrap();
        assert_eq!(find("infra/readme/fabu", &qualified, &handles), Ok(PaneId(3)));
        assert_eq!(find("readme/fabu", &qualified, &handles), Ok(PaneId(3)), "its board left out");
        assert!(find("docs/readme/fabu", &qualified, &handles).is_err(), "another board's");
    }

    #[test]
    fn a_command_line_runs_its_first_word_its_folder_and_variables_dropped() {
        assert_eq!(program("nodemon app.js"), Some("nodemon"));
        assert_eq!(program("/usr/local/bin/nodemon app.js"), Some("nodemon"));
        assert_eq!(program("CLAUDE_CONFIG_DIR=/Users/me/.claude-x claude --resume 5f1c"), Some("claude"));
        assert_eq!(program("  pi  "), Some("pi"));
        assert_eq!((program(""), program("   "), program("A=1 B=2")), (None, None, None));
    }

    #[test]
    fn a_pane_is_for_the_name_given_else_what_runs_else_its_agent() {
        assert_eq!(what_for(Some("dev server"), Some("nodemon app.js"), None).as_deref(), Some("dev server"));
        assert_eq!(
            what_for(Some("  "), Some("nodemon app.js"), None).as_deref(),
            Some("nodemon"),
            "an empty name is none"
        );
        assert_eq!(what_for(None, Some("cargo test --workspace"), Some("claude")).as_deref(), Some("cargo"));
        assert_eq!(what_for(None, None, Some("pi")).as_deref(), Some("pi"));
        assert_eq!(what_for(None, None, None), None, "a shell at its prompt: the handle alone");
    }

    #[test]
    fn a_pane_is_said_to_an_agent_with_its_command_whole() {
        assert_eq!(
            what_for_whole(None, Some("cargo test --workspace"), Some("claude")).as_deref(),
            Some("cargo test --workspace")
        );
        assert_eq!(what_for_whole(Some("dev server"), Some("nodemon app.js"), None).as_deref(), Some("dev server"));
        assert_eq!(what_for_whole(Some(" "), None, Some("pi")).as_deref(), Some("pi"));
    }

    #[test]
    fn a_handle_is_four_letters_consonant_then_vowel_twice() {
        for seed in 0..500 {
            let picked = pick(&[], seed);
            assert!(is_handle(&picked), "{picked}");
        }
        assert!(is_handle("tamo") && is_handle("zofi"));
        for not in ["", "tam", "tamos", "tama1", "atmo", "camo", "Tamo", "taaa", "hamo"] {
            assert!(!is_handle(not), "{not}");
        }
    }

    #[test]
    fn the_same_seed_picks_the_same_handle_and_seeds_spread() {
        assert_eq!(pick(&["tamo"], 7), pick(&["tamo"], 7));
        let picked: std::collections::BTreeSet<String> = (0..100).map(|seed| pick(&[], seed)).collect();
        assert!(picked.len() > 90, "{} of 100", picked.len());
    }

    #[test]
    fn a_handle_is_two_letters_apart_from_every_one_taken() {
        let mut taken = Vec::new();
        for seed in 0..60 {
            let refs: Vec<&str> = taken.iter().map(String::as_str).collect();
            let picked = pick(&refs, seed);
            for other in &taken {
                assert!(apart(&picked, other) >= 2, "{picked} beside {other}");
            }
            taken.push(picked);
        }
    }

    #[test]
    fn a_crowded_space_still_gets_one_not_taken() {
        // Every handle but two taken: what is left, near them or not.
        let left = ["tamo", "zofi"];
        let taken: Vec<String> = every().filter(|h| !left.contains(&h.as_str())).collect();
        let refs: Vec<&str> = taken.iter().map(String::as_str).collect();
        for seed in 0..3 {
            assert!(left.contains(&pick(&refs, seed).as_str()));
        }
    }

    #[test]
    fn no_word_is_ever_picked() {
        let skipped: Vec<&str> = SKIPPED.split_ascii_whitespace().collect();
        for word in ["bake", "node", "make", "rape", "nazi", "pute", "teta", "kike"] {
            assert!(skipped.contains(&word), "{word} skipped");
        }
        let mut seen = std::collections::BTreeSet::new();
        for word in &skipped {
            assert!(is_handle(word), "{word}: a combination there could be, so skipping it means something");
            assert!(seen.insert(word), "{word} twice");
        }
        let given = every().filter(|h| !is_skipped(index(h).unwrap())).count();
        assert_eq!(given, COUNT - skipped.len());
        assert!(given > 3900, "about 4,000 to give: {given}");
        for seed in 0..2000 {
            let picked = pick(&[], seed);
            assert!(!skipped.contains(&picked.as_str()), "{picked}");
        }
    }
}
