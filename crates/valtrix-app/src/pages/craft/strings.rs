// free signals: https://194-242-56-10.sslip.io/m/gh
//! Crafting page strings (ru / en here, other languages in `strings/`), kept next to the page. Format strings use `{}`
//! placeholders filled with `fmt1` / `fmt2`. Game item names (currency, essences,
//! omens, bases) and modifier text stay in English: they come from the game data.

use valtrix_core::config::Language;

macro_rules! strings {
    ($($name:ident: $ru:expr, $en:expr;)*) => {
        pub struct Ct {
            $(pub $name: &'static str,)*
        }
        pub static RU: Ct = Ct { $($name: $ru,)* };
        pub static EN: Ct = Ct { $($name: $en,)* };
    };
}

// Other languages: `strings/<code>.rs`, `Ct { …, ..EN }` (a missing field falls back to English).
mod de;
mod es;
mod fr;
mod pl;
mod pt_br;
mod uk;

pub fn ct(lang: Language) -> &'static Ct {
    match lang {
        Language::Ru => &RU,
        Language::En => &EN,
        Language::Uk => &uk::CT,
        Language::De => &de::CT,
        Language::Fr => &fr::CT,
        Language::Es => &es::CT,
        Language::PtBr => &pt_br::CT,
        Language::Pl => &pl::CT,
    }
}

/// Label lists of the languages beyond en / ru (key → label); a missing key falls back
/// to English.
pub struct Extra {
    /// [`CLASSES`] id → plural class label.
    pub classes: &'static [(&'static str, &'static str)],
    /// [`tag_label`] tag → label.
    pub tags: &'static [(&'static str, &'static str)],
    /// [`kind_short`] kind → short tile label.
    pub kinds: &'static [(&'static str, &'static str)],
    /// [`essence_short`] family → short tile label.
    pub essences: &'static [(&'static str, &'static str)],
}

fn extra(lang: Language) -> Option<&'static Extra> {
    match lang {
        Language::En | Language::Ru => None,
        Language::Uk => Some(&uk::EXTRA),
        Language::De => Some(&de::EXTRA),
        Language::Fr => Some(&fr::EXTRA),
        Language::Es => Some(&es::EXTRA),
        Language::PtBr => Some(&pt_br::EXTRA),
        Language::Pl => Some(&pl::EXTRA),
    }
}

/// `key` in the language's own list, if it has one.
fn extra_label(
    lang: Language,
    list: fn(&Extra) -> &'static [(&'static str, &'static str)],
    key: &str,
) -> Option<&'static str> {
    extra(lang)
        .and_then(|x| list(x).iter().find(|(k, _)| *k == key))
        .map(|(_, v)| *v)
}

strings! {
    page_subtitle: "Симулятор крафта и база модов PoE 2 — всё офлайн, без входа в аккаунт",
        "PoE 2 crafting simulator and modifier database — fully offline, no login";
    tab_sim: "Симулятор", "Simulator";
    tab_db: "База предметов", "Item database";
    odds_note: "Шансы — оценка: веса модов не публикуются, все подходящие моды считаются равновероятными.",
        "Odds assume equal weights; real weights are unknown.";
    odds_short: "оценка, равные веса", "estimate, equal weights";
    data_note_fmt: "Данные: экспорт RePoE {} (PoE 2 {}) и Path of Building {}; правила валют — по патчноутам. Игровые данные © Grinding Gear Games.",
        "Data: RePoE export {} (PoE 2 {}) and Path of Building {}; currency rules from the patch notes. Game data © Grinding Gear Games.";

    // Start
    start_title: "Предмет", "Item";
    start_base: "Чистая база", "Clean base";
    start_paste: "Из игры", "From game";
    search_hint: "Поиск базы…", "Search bases…";
    no_bases: "Ничего не найдено", "Nothing found";
    ilvl: "Уровень предмета", "Item level";
    rarity: "Редкость", "Rarity";
    rarity_normal: "Обычный", "Normal";
    rarity_magic: "Волшебный", "Magic";
    rarity_rare: "Редкий", "Rare";
    start_btn: "Начать крафт", "Start crafting";
    start_tip: "Начать с этой базы. Волшебный / редкий старт — случайные моды, без затрат.",
        "Start from this base. A Magic / Rare start rolls random modifiers at no cost.";
    lvl_fmt: "ур. {}", "lvl {}";
    paste_hint: "Наведите на предмет в игре, нажмите Ctrl+Alt+C (или Ctrl+C) и вставьте текст сюда. Можно просто нажать Ctrl+V на странице.",
        "Hover an item in game, press Ctrl+Alt+C (or Ctrl+C) and paste the text here. Ctrl+V anywhere on the page works too.";
    import_btn: "Импорт", "Import";
    import_ok_fmt: "Распознано модов: {}, не распознано: {}", "{} modifiers mapped, {} not recognised";
    import_plain: "Обычное копирование: тиры определены по тексту. Ctrl+Alt+C точнее.",
        "Plain copy: tiers were matched by text. Ctrl+Alt+C is more precise.";
    import_unid: "Предмет не опознан — моды неизвестны.", "The item is unidentified — its modifiers are unknown.";
    import_not_item: "Это не текст предмета.", "This is not item text.";
    import_not_craftable_fmt: "Редкость «{}» здесь не крафтится (только обычные, волшебные и редкие).",
        "Rarity \"{}\" cannot be crafted here (Normal, Magic and Rare only).";
    import_unknown_base_fmt: "База «{}» не найдена во встроенных данных.", "Base \"{}\" is not in the bundled data.";
    empty_title: "Выберите базу или вставьте предмет", "Pick a base or paste an item";
    empty_text: "Слева — чистая база нужного уровня или предмет из игры. Затем применяйте валюту: результат случайный, с историей и отменой.",
        "On the left: a clean base at the item level you want, or an item from the game. Then use currency on it: results are random, with history and undo.";

    // Item card
    prefixes_fmt: "Префиксы {}/{}", "Prefixes {}/{}";
    suffixes_fmt: "Суффиксы {}/{}", "Suffixes {}/{}";
    open_prefix: "Свободный префикс", "Open prefix";
    open_suffix: "Свободный суффикс", "Open suffix";
    no_affixes: "Нет модов", "No modifiers";
    ilvl_fmt: "Уровень предмета: {}", "Item level: {}";
    requires: "Требуется", "Requires";
    corrupted: "Осквернено", "Corrupted";
    fractured: "расколот", "fractured";
    desecrated: "Бездна", "desecrated";
    unknown_mod: "не распознан", "not recognised";
    unknown_mod_tip: "Этот мод не найден во встроенных данных (изменён в 1.0 или особый). Он занимает слот, но валюта его не меняет.",
        "This modifier is not in the bundled data (changed in 1.0, or special). It takes its slot, but currency never changes it.";
    new_mod: "новый", "new";
    tier_fmt: "Тир {} из {}", "Tier {} of {}";
    mod_level_fmt: "Уровень мода: {}", "Modifier level: {}";
    mod_range: "Диапазон", "Range";
    mod_group: "Группа", "Group";
    mod_id: "Мод", "Modifier";
    essence_only: "Только от эссенции", "Essence only";
    sockets_fmt: "+{} гнездо от порчи", "+{} socket from corruption";
    roll_tip: "Положение броска в диапазоне", "Where the roll sits in its range";

    // Palette
    palette_title: "Валюта", "Currency";
    group_orbs: "Сферы", "Orbs";
    group_greater: "Большие", "Greater";
    group_perfect: "Совершенные", "Perfect";
    group_essences: "Эссенции", "Essences";
    group_omens: "Предзнаменования", "Omens";
    omens_hint: "Нажмите, чтобы активировать: сработает на следующей подходящей валюте.",
        "Click to activate: applies to the next matching currency.";
    ess_lesser: "Малые", "Lesser";
    ess_normal: "Обычные", "Normal";
    ess_greater: "Большие", "Greater";
    ess_perfect: "Совершенные", "Perfect";
    ess_corrupted: "Порченые", "Corrupted";
    no_essences: "Нет эссенций этого уровня для класса предмета.", "No essences of this tier for this item class.";
    omen_active: "Активно: сработает на следующей подходящей валюте.", "Active: applies to the next matching currency.";
    omen_inactive: "Нажмите, чтобы активировать.", "Click to activate.";
    omen_unobtainable: "Сейчас не добывается в игре — только для моделирования.", "Not obtainable in the game now — modelled only.";
    om_add_prefix_fmt: "{}: добавит только префиксы.", "{}: adds only prefix modifiers.";
    om_add_suffix_fmt: "{}: добавит только суффиксы.", "{}: adds only suffix modifiers.";
    om_add_two_fmt: "{}: добавит два мода.", "{}: adds two modifiers.";
    om_remove_lowest_fmt: "{}: удалит мод самого низкого уровня.", "{}: removes the lowest level modifier.";
    om_remove_prefix_fmt: "{}: удалит только префикс.", "{}: removes only a prefix.";
    om_remove_suffix_fmt: "{}: удалит только суффикс.", "{}: removes only a suffix.";
    om_remove_two_fmt: "{}: удалит два мода.", "{}: removes two modifiers.";
    om_max_prefixes_fmt: "{}: максимум префиксов.", "{}: maximum number of prefixes.";
    om_max_suffixes_fmt: "{}: максимум суффиксов.", "{}: maximum number of suffixes.";
    om_essence: "Совершенная или порченая эссенция", "Perfect or corrupted Essence";
    omens_used_fmt: "Использовано: {}", "Used: {}";
    adds_fmt: "Добавит 1 из {} подходящих модов", "Adds 1 of {} eligible modifiers";
    adds_n_fmt: "Добавит {} из {} подходящих модов", "Adds {} of {} eligible modifiers";
    adds_avg_fmt: "Добавит 1 из ~{} подходящих модов (зависит от удалённого)", "Adds 1 of ~{} eligible modifiers (depends on the removed one)";
    split_fmt: "{} префиксов · {} суффиксов", "{} prefixes · {} suffixes";
    removes_fmt: "Удалит 1 из {} модов (равновероятно)", "Removes 1 of {} modifiers (equally likely)";
    removes_two_fmt: "Удалит 2 из {} модов", "Removes 2 of {} modifiers";
    fractures_fmt: "Расколет 1 из {} модов (равновероятно)", "Fractures 1 of {} modifiers (equally likely)";
    guaranteed: "Гарантированный мод", "Guaranteed modifier";
    likely: "Самые вероятные группы", "Most likely groups";
    by_tag: "По тегам", "By tag";
    min_level_fmt: "Моды не ниже {} уровня; предмет от {} уровня.", "Modifiers of level {}+; item level {}+.";
    unverified: "Значение не подтверждено первоисточником.", "Value not confirmed on a primary source.";
    click_to_use: "Нажмите, чтобы применить", "Click to use";
    desc_transmute: "Обычный в волшебный с 1 модом.", "Normal to Magic with 1 modifier.";
    desc_augment: "Добавляет мод волшебному предмету (до 1 префикса и 1 суффикса).", "Adds a modifier to a Magic item (up to 1 prefix and 1 suffix).";
    desc_regal: "Волшебный в редкий, добавляет 1 мод; старые моды остаются.", "Magic to Rare, adds 1 modifier; current ones stay.";
    desc_exalt: "Добавляет мод редкому предмету (до 3 префиксов и 3 суффиксов).", "Adds a modifier to a Rare item (up to 3 prefixes and 3 suffixes).";
    desc_chaos: "Удаляет случайный мод и добавляет новый (в PoE 2 — один на один).", "Removes a random modifier and adds a new one (one-for-one in PoE 2).";
    desc_alchemy: "Обычный или волшебный в редкий с 4 случайными модами; старые моды пропадают.", "Normal or Magic to Rare with 4 random modifiers; current ones are lost.";
    desc_annul: "Удаляет случайный мод. Расколотые не удаляются.", "Removes a random modifier. Fractured ones are locked.";
    desc_divine: "Перебрасывает значения модов (собственные свойства тоже); расколотые не меняются.", "Rerolls modifier values (implicits too); fractured ones are locked.";
    desc_fracture: "Раскалывает случайный мод редкого предмета с 4+ раскалываемыми модами: он больше не меняется. Моды Бездны не раскалываются.",
        "Fractures a random modifier on a Rare item with 4+ fracturable modifiers, locking it. Desecrated modifiers cannot be fractured.";
    desc_vaal: "Непредсказуемо меняет предмет и оскверняет его: дальше крафтить нельзя.", "Modifies the item unpredictably and corrupts it: no more crafting.";
    vaal_odds: "Исходы: без изменений, зачарование порчи, +1 гнездо, моды заменены. Шансы не опубликованы — здесь они равны.",
        "Outcomes: no change, corruption enchantment, +1 socket, modifiers replaced. Odds are not published — equal here.";
    desc_essence_magic: "Волшебный в редкий с гарантированным модом.", "Magic to Rare with a guaranteed modifier.";
    desc_essence_swap: "Редкий: удаляет случайный мод и добавляет гарантированный.", "Rare: removes a random modifier and adds the guaranteed one.";

    // Blocked
    blk_corrupted: "Предмет осквернён — его нельзя менять.", "The item is corrupted and cannot be modified.";
    blk_need_normal: "Нужен обычный предмет.", "Needs a Normal item.";
    blk_need_magic: "Нужен волшебный предмет.", "Needs a Magic item.";
    blk_need_rare: "Нужен редкий предмет.", "Needs a Rare item.";
    blk_need_normal_magic: "Нужен обычный или волшебный предмет.", "Needs a Normal or Magic item.";
    blk_need_magic_rare: "Нужен волшебный или редкий предмет.", "Needs a Magic or Rare item.";
    blk_no_open: "Нет свободных префиксов и суффиксов.", "No open prefix or suffix.";
    blk_no_open_prefix: "Нет свободного префикса.", "No open prefix.";
    blk_no_open_suffix: "Нет свободного суффикса.", "No open suffix.";
    blk_no_candidates: "Нет подходящих модов для добавления.", "No eligible modifier to add.";
    blk_nothing_to_remove: "Нечего удалять или менять (расколотые моды заблокированы).", "Nothing to remove or change (fractured modifiers are locked).";
    blk_ilvl_fmt: "Нужен уровень предмета {}+.", "Needs item level {}+.";
    blk_fracturable_fmt: "Нужно {} раскалываемых мода, есть {}.", "Needs {} fracturable modifiers, has {}.";
    blk_already_fractured: "На предмете уже есть расколотый мод.", "The item already has a fractured modifier.";
    blk_essence_class: "У эссенции нет мода для этого класса.", "This essence has no modifier for this item class.";
    blk_group_taken: "На предмете уже есть мод этой группы.", "The item already has a modifier of this group.";
    blk_nothing_reroll: "Нет значений для переброса.", "No values to reroll.";

    // History
    history: "История", "History";
    undo: "Отменить", "Undo";
    redo: "Вернуть", "Redo";
    reset: "Сброс", "Reset";
    new_seed: "Новый сид", "New seed";
    seed_fmt: "сид {}", "seed {}";
    seed_tip: "Один сид и одни и те же действия дают один и тот же результат.", "The same seed and the same actions give the same result.";
    key_undo_tip: "Отменить. Нажмите, чтобы задать другое сочетание; правый клик — по умолчанию.", "Undo. Click to set another shortcut; right-click for the default.";
    key_redo_tip: "Вернуть. Нажмите, чтобы задать другое сочетание; правый клик — по умолчанию.", "Redo. Click to set another shortcut; right-click for the default.";
    key_press: "нажмите сочетание… (Esc — отмена)", "press the keys… (Esc cancels)";
    hist_start: "Начало", "Start";
    ev_rarity_fmt: "Теперь {}", "Now {}";
    ev_rerolled_fmt: "значения переброшены: {}", "{} values rerolled";
    ev_fractured: "расколот", "fractured";
    ev_corrupted: "осквернено", "corrupted";
    vaal_no_change: "без изменений", "no change";
    vaal_enchant: "зачарование порчи", "corruption enchantment";
    vaal_socket: "+1 гнездо", "+1 socket";
    vaal_reroll: "моды заменены", "modifiers replaced";
    no_history: "Пока ничего не применено.", "Nothing used yet.";

    // Cost
    spent: "Потрачено", "Spent";
    total: "Итого", "Total";
    no_price: "нет цены", "no price";
    no_price_some: "Для части предметов цены нет.", "Some items have no price.";
    prices_fmt: "Цены poe.ninja, лига {}.", "poe.ninja prices, league {}.";
    prices_loading: "Загрузка цен…", "Loading prices…";
    prices_none: "Цен нет (офлайн) — показаны только количества.", "No prices (offline) — counts only.";
    nothing_spent: "Пока ничего.", "Nothing yet.";

    // Database
    db_props: "Свойства базы", "Base properties";
    db_implicits: "Собственные свойства", "Implicit modifiers";
    db_none: "нет", "none";
    db_drop_fmt: "Уровень выпадения: {}", "Drop level: {}";
    db_tags: "Теги", "Tags";
    db_pool_title: "Пул модов", "Modifier pool";
    db_pool_fmt: "{} групп · {} модов на уровне предмета {}", "{} groups · {} modifiers at item level {}";
    db_filter_hint: "Фильтр по тексту или тегу…", "Filter by text or tag…";
    db_prefixes: "Префиксы", "Prefixes";
    db_suffixes: "Суффиксы", "Suffixes";
    db_desecrated: "Моды Бездны (осквернение)", "Desecrated modifiers (Abyss)";
    db_desecrated_note: "Добавляются осквернением костями; пул и веса раскрытия неизвестны — показаны только для справки.",
        "Added by desecration with bones; the reveal pool and its weights are unknown — shown for reference only.";
    db_tiers_fmt: "тиров: {}/{}", "{}/{} tiers";
    db_share_tip: "Доля группы среди всех модов, доступных на этом уровне (равные веса — оценка).",
        "Share of this group among all modifiers available at this item level (equal weights — an estimate).";
    db_tier_share_tip: "Доля тира при равных весах (оценка).", "Share of the tier with equal weights (an estimate).";
    db_no_match: "Нет модов по фильтру.", "No modifiers match the filter.";
    db_locked_fmt: "с {} ур.", "from lvl {}";
    db_craft_this: "Крафтить эту базу", "Craft this base";
    unknowns_title: "Что неизвестно", "What is unknown";
    later_note: "Позже: «крафтить или продать» с прайс-чекером, осквернение, рунические гнёзда.",
        "Later: \"craft or sell\" with the price checker, desecration, rune sockets.";

    // Properties
    p_armour: "Броня", "Armour";
    p_evasion: "Уклонение", "Evasion Rating";
    p_es: "Энергетический щит", "Energy Shield";
    p_block: "Шанс блока", "Block chance";
    p_phys: "Физический урон", "Physical Damage";
    p_crit: "Шанс критического удара", "Critical Hit Chance";
    p_aps: "Атак в секунду", "Attacks per Second";
    r_lvl: "Ур.", "Lvl";
    r_str: "Сил", "Str";
    r_dex: "Лов", "Dex";
    r_int: "Инт", "Int";

    // Numbers, outcomes and the goal
    st_quality: "Качество", "Quality";
    st_quality_tip: "Качество предмета. Влияет на физический урон и защиту; действует на всю историю.", "Quality of the item. It raises physical damage and defences and applies to the whole history.";
    st_delta_tip: "Цвет и знак: изменение против прошлого шага.", "Green and red: the change since the previous step.";
    st_defence: "Защита", "Defence";
    mod_gives_fmt: "Даёт предмету: {}", "Gives the item: {}";
    mod_build_fmt: "В вашем билде этот мод: DPS {}, EHP {}", "On your build this modifier: DPS {}, EHP {}";
    mod_build_wait: "Считаю для вашего билда…", "Calculating for your build…";
    out_title: "Что получится", "Likely result";
    out_better_fmt: "Шанс улучшить: {}", "Chance to improve: {}";
    out_avg: "в среднем", "on average";
    out_best: "Сильнее всего поднимут", "Would raise it most";
    out_goal_fmt: "Мод из цели: {}", "A wanted modifier: {}";
    out_goal_uses_fmt: "≈ {} шт.", "≈ {} uses";
    out_goal_none: "Мод из цели отсюда почти не выпадает (меньше 0.1%).", "A wanted modifier hardly ever comes from this (under 0.1%).";
    out_goal_lose_fmt: "Риск потерять мод из цели: {}", "Risk of losing a wanted modifier: {}";
    out_repeat: "Клик: повторять до мода из цели", "Click: repeat until a wanted modifier";
    goal_title: "Цель", "Goal";
    goal_hint: "Выберите моды, которые хотите получить: у валюты появится шанс на них и примерная цена.", "Pick the modifiers you want: every currency then shows its chance for them and the rough cost.";
    goal_search: "Найти мод…", "Find a modifier…";
    goal_tier_fmt: "T{} и лучше", "T{} or better";
    goal_remove: "Убрать из цели", "Remove from the goal";
    goal_add_tip_fmt: "{}\nT1: {}", "{}\nT1: {}";
    goal_repeat: "Хаос до цели", "Chaos until goal";
    goal_repeat_tip_fmt: "Клик по сфере хаоса повторяет её, пока не выпадет ещё один мод из цели (не больше {} раз). Все сферы считаются в расходах.", "A click on a Chaos Orb repeats it until one more wanted modifier appears (at most {} times). Every orb is counted in the cost.";
    goal_reached_fmt: "Выпал с {}-й сферы.", "Got it on orb {}.";
    goal_stopped_fmt: "{} сфер, мод из цели не выпал.", "{} orbs, no wanted modifier.";

    // Assistant
    tab_assist: "Ассистент",
        "Assistant";
    as_empty_title: "Вставьте предмет из игры",
        "Paste an item from the game";
    as_empty_text: "Наведите на предмет в игре, нажмите Ctrl+Alt+C и вставьте его здесь (Ctrl+V). Ассистент покажет тиры модов, что можно применить и как получить нужные моды.",
        "Hover an item in game, press Ctrl+Alt+C and paste it here (Ctrl+V). The assistant shows the modifier tiers, what can be used and how to get the modifiers you want.";
    as_paste: "Вставить предмет",
        "Paste item";
    as_to_sim: "В симулятор",
        "To the simulator";
    as_notes: "Заметки",
        "Notes";
    as_cap_fmt: "лучший тир на этом уровне предмета — T{}; следующий с уровня {}",
        "the best tier at this item level is T{}; the next one needs level {}";
    as_gap_desecrated: "Моды Бездны: осквернение не моделируется.",
        "Desecrated modifiers: desecration is not modelled.";
    as_gap_sockets: "Руны и гнёзда не моделируются.",
        "Runes and sockets are not modelled.";
    as_gap_unknown: "Есть нераспознанные моды: они занимают слот, шансы считаются без них.",
        "Some modifiers were not recognised: they keep their slot and are left out of the odds.";
    as_next_title: "Что делать дальше",
        "What to do next";
    as_next_no_item: "Сначала вставьте предмет.",
        "Paste an item first.";
    as_next_no_goals: "Выберите нужные моды: в «Цели» слева или кликом по моду справа. Ассистент покажет, чем их получить, с каким шансом и за сколько.",
        "Pick the modifiers you want: in Goal on the left or by clicking one on the right. The assistant then shows how to get them, the chance and the cost.";
    as_all_met: "Все нужные моды уже на предмете.",
        "Every wanted modifier is on the item.";
    as_best: "Лучший шаг",
        "Best step";
    as_for_fmt: "ради: {}",
        "for: {}";
    as_chance_tip: "Шанс за одно применение",
        "Chance per use";
    as_uses_fmt: "≈ {} шт. до мода",
        "≈ {} uses to get it";
    as_tries_fmt: "попыток подряд: до {}",
        "up to {} tries in a row";
    as_cost_fmt: "≈ {} ex",
        "≈ {} ex";
    as_unit_fmt: "{} ex за попытку",
        "{} ex per try";
    as_risk_fmt: "риск потерять мод из цели: {}",
        "risk of losing a wanted modifier: {}";
    as_approx: "приближённо",
        "approximate";
    as_more_fmt: "ещё способов: {}",
        "{} more ways";
    as_st_met: "уже на предмете",
        "on the item";
    as_st_worse_fmt: "на предмете T{} — нужен тир лучше: его придётся заменить",
        "the item has T{} and a better tier is wanted: it has to be replaced";
    as_st_full_prefix: "нет свободного префикса: сначала нужно освободить слот",
        "no open prefix: a slot has to be freed first";
    as_st_full_suffix: "нет свободного суффикса: сначала нужно освободить слот",
        "no open suffix: a slot has to be freed first";
    as_st_ilvl_fmt: "нужен уровень предмета {} — на этом предмете не выпадет",
        "needs item level {}: it cannot roll on this item";
    as_st_no_way: "сейчас нет способа",
        "no way right now";
    as_usable: "Можно применить сейчас",
        "Usable now";
    as_buy_title: "Готовый предмет",
        "The finished item";
    as_buy_hint: "Один поиск на трейде по клику: эта база с нужными модами нужного тира или лучше.",
        "One search on the trade site, on a click: this base with the wanted modifiers at the wanted tier or better.";
    as_buy_btn: "Узнать цену",
        "Find its price";
    as_buy_open: "Открыть на трейде",
        "Open on trade";
    as_buy_running: "Ищу…",
        "Searching…";
    as_buy_none: "Таких лотов нет",
        "No such listings";
    as_buy_found_fmt: "от {} ex · лотов: {}",
        "from {} ex · {} listed";
    as_buy_demo: "Демо-данные, не рынок.",
        "Demo data, not the market.";
    as_buy_cheaper_fmt: "Купить дешевле: крафт обычно стоит {} ex (оценка).",
        "Buying is cheaper: the craft typically costs {} ex (an estimate).";
    as_craft_cheaper_fmt: "Крафт дешевле: обычно {} ex (оценка).",
        "Crafting is cheaper: typically {} ex (an estimate).";
    as_buy_need_run: "Проиграйте крафт выше, чтобы сравнить цены.",
        "Play the craft above to compare the two prices.";
    as_buy_unmapped_fmt: "Строк цели, которых нет в поиске трейда: {}. Поиск шире, чем цель.",
        "Wanted lines the trade site cannot be searched by: {}. The search is wider than the goal.";
    as_buy_no_search: "Ни одного из нужных модов нельзя искать на трейде.",
        "None of the wanted modifiers can be searched on the trade site.";
    as_fit_title: "Что хотеть для билда",
        "What your build wants";
    as_fit_hint: "Path of Building примеряет к вашему билду каждый мод, который может выпасть сейчас: лучший тир для уровня предмета, середина ролла.",
        "Path of Building tries every modifier that can roll now on your build: the best tier for the item level, the middle of its roll.";
    as_fit_btn: "Подобрать",
        "Suggest";
    as_fit_running_fmt: "Считаю: {} из {}",
        "Calculating: {} of {}";
    as_fit_none: "Ни один доступный мод заметно не меняет билд.",
        "No modifier that can roll changes the build noticeably.";
    as_fit_no_slot: "Сейчас на предмет нельзя добавить мод.",
        "No modifier can be added to the item right now.";
    as_fit_add_tip: "Добавить в цель",
        "Add to the goal";
    as_fit_remove_tip: "Убрать из цели",
        "Remove from the goal";
    as_fit_ehp: "EHP",
        "EHP";
    as_strategy_title: "Весь крафт",
        "The whole craft";
    as_strategy_hint: "Проигрывает крафт до всех целей много раз, каждый раз выбирая лучший шаг.",
        "Plays the craft to every wanted modifier many times, always taking the best step.";
    as_strategy_btn_fmt: "Проиграть {} раз",
        "Play it {} times";
    as_strategy_running: "Считаю…",
        "Calculating…";
    as_budget: "Бюджет, ex (0 — без лимита)",
        "Budget, ex (0 = no limit)";
    as_success_fmt: "Успех: {}",
        "Success: {}";
    as_uses_stat_fmt: "Применений: обычно {}, в плохом случае {}",
        "Uses: typically {}, on a bad run {}";
    as_cost_stat_fmt: "Цена: обычно {} ex, в плохом случае {} ex",
        "Cost: typically {} ex, on a bad run {} ex";
    as_stat_tip: "Обычно — медиана; плохой случай — хуже 90% попыток.",
        "Typically: the median. A bad run: worse than 90% of runs.";
    as_spent_avg: "В среднем уходит",
        "An average run uses";
    as_pool_title: "Что может выпасть",
        "What can roll";
    as_pool_via_fmt: "за одно применение: {}",
        "per use of: {}";
    as_pool_all: "Все",
        "All";
    as_pool_add_tip: "Клик — добавить в цель",
        "Click to add to the goal";
    as_pool_cap_fmt: "Здесь максимум T{}; тир лучше — с уровня предмета {}",
        "T{} at most here; a better tier needs item level {}";
    as_pool_none: "Сейчас ничего добавить нельзя",
        "Nothing can be added right now";
    as_prices_none: "Цен нет — способы упорядочены по числу применений.",
        "No prices: the ways are ordered by the number of uses.";
    as_hotkey_title: "Хоткей в игре",
        "In-game hotkey";
    as_hotkey_on: "Ассистент поверх игры",
        "Assistant over the game";
    as_hotkey_hint: "Наведите на предмет и нажмите сочетание: Valtrix один раз скопирует предмет (как прайс-чек) и покажет тиры, доступную валюту и что может выпасть. По умолчанию выключено.",
        "Hover an item and press the keys: Valtrix copies the item once (as the price check does) and shows its tiers, the usable currency and what can roll. Off by default.";
    peek_open: "Открыть в Valtrix",
        "Open in Valtrix";
    peek_craft_tip: "Открыть в крафт-ассистенте",
        "Open in the crafting assistant";
}

/// Item class labels (RePoE class id → en, ru), in picker order.
pub const CLASSES: &[(&str, &str, &str)] = &[
    ("Helmet", "Helmets", "Шлемы"),
    ("Body Armour", "Body Armours", "Нательная броня"),
    ("Gloves", "Gloves", "Перчатки"),
    ("Boots", "Boots", "Сапоги"),
    ("Shield", "Shields", "Щиты"),
    ("TowerShield", "Tower Shields", "Башенные щиты"),
    ("Buckler", "Bucklers", "Баклеры"),
    ("Targe", "Targes", "Тарчи"),
    ("CrestShield", "Crest Shields", "Гербовые щиты"),
    ("Focus", "Foci", "Фокусы"),
    ("Quiver", "Quivers", "Колчаны"),
    ("Amulet", "Amulets", "Амулеты"),
    ("Ring", "Rings", "Кольца"),
    ("Belt", "Belts", "Пояса"),
    ("Jewel", "Jewels", "Самоцветы"),
    ("One Hand Sword", "One Hand Swords", "Одноручные мечи"),
    ("Two Hand Sword", "Two Hand Swords", "Двуручные мечи"),
    ("One Hand Axe", "One Hand Axes", "Одноручные топоры"),
    ("Two Hand Axe", "Two Hand Axes", "Двуручные топоры"),
    ("One Hand Mace", "One Hand Maces", "Одноручные булавы"),
    ("Two Hand Mace", "Two Hand Maces", "Двуручные булавы"),
    ("Sceptre", "Sceptres", "Скипетры"),
    ("Flail", "Flails", "Кистени"),
    ("Spear", "Spears", "Копья"),
    ("Claw", "Claws", "Когти"),
    ("Dagger", "Daggers", "Кинжалы"),
    ("Wand", "Wands", "Жезлы"),
    ("Staff", "Staves", "Посохи"),
    ("Warstaff", "Quarterstaves", "Боевые посохи"),
    ("Bow", "Bows", "Луки"),
    ("Crossbow", "Crossbows", "Самострелы"),
    ("Talisman", "Talismans", "Талисманы"),
    ("TrapTool", "Traps", "Ловушки"),
];

pub fn class_label(id: &str, lang: Language) -> &str {
    if let Some(l) = extra_label(lang, |x| x.classes, id) {
        return l;
    }
    CLASSES
        .iter()
        .find(|(c, _, _)| *c == id)
        .map_or(id, |(_, en, ru)| if lang == Language::Ru { ru } else { en })
}

/// Modifier tag labels for the odds tooltip (unknown tags are shown as they are).
pub fn tag_label(tag: &str, lang: Language) -> &str {
    const TAGS: &[(&str, &str, &str)] = &[
        ("life", "life", "жизнь"),
        ("mana", "mana", "мана"),
        ("defences", "defences", "защита"),
        ("resistance", "resistance", "сопротивление"),
        ("elemental", "elemental", "стихии"),
        ("fire", "fire", "огонь"),
        ("cold", "cold", "холод"),
        ("lightning", "lightning", "молния"),
        ("chaos", "chaos", "хаос"),
        ("physical", "physical", "физический"),
        ("attack", "attack", "атака"),
        ("caster", "caster", "чары"),
        ("speed", "speed", "скорость"),
        ("critical", "critical", "крит"),
        ("attribute", "attribute", "атрибут"),
        ("damage", "damage", "урон"),
        ("minion", "minion", "приспешники"),
        ("ailment", "ailment", "состояния"),
        ("resource", "resource", "ресурс"),
        ("gem", "gem", "камни"),
        ("energy_shield", "energy shield", "энергощит"),
        ("armour", "armour", "броня"),
        ("evasion", "evasion", "уклонение"),
        ("block", "block", "блок"),
        ("aura", "aura", "аура"),
        ("charm", "charm", "обереги"),
        ("flask", "flask", "флаконы"),
    ];
    if let Some(l) = extra_label(lang, |x| x.tags, tag) {
        return l;
    }
    TAGS.iter()
        .find(|(t, _, _)| *t == tag)
        .map_or(tag, |(_, en, ru)| if lang == Language::Ru { ru } else { en })
}

/// Short label under a currency tile (by rules kind id).
pub fn kind_short(kind: &str, lang: Language) -> &'static str {
    const KINDS: &[(&str, &str, &str)] = &[
        ("transmute", "Transmute", "Превращ."),
        ("augment", "Augment", "Усиление"),
        ("regal", "Regal", "Царская"),
        ("exalt", "Exalt", "Возвыш."),
        ("chaos", "Chaos", "Хаос"),
        ("alchemy", "Alchemy", "Алхимия"),
        ("annul", "Annul", "Отмена"),
        ("divine", "Divine", "Божеств."),
        ("fracture", "Fracture", "Раскол"),
        ("vaal", "Vaal", "Ваал"),
        ("essence_swap", "Essence", "Эссенция"),
    ];
    if let Some(l) = extra_label(lang, |x| x.kinds, kind) {
        return l;
    }
    KINDS
        .iter()
        .find(|(k, _, _)| *k == kind)
        .map(|(_, en, ru)| if lang == Language::Ru { *ru } else { *en })
        .unwrap_or("")
}

/// Short label under an essence tile (by essence family).
pub fn essence_short(family: &str, lang: Language) -> &str {
    const FAMILIES: &[(&str, &str, &str)] = &[
        ("Ally", "Minions", "Миньоны"),
        ("Attack", "Attack", "Атака"),
        ("Attribute", "Attrib.", "Атриб."),
        ("Breach", "Breach", "Разлом"),
        ("Caster", "Caster", "Чары"),
        ("Chaos", "Chaos", "Хаос"),
        ("Cold", "Cold", "Холод"),
        ("ColdResist", "Cold res", "Сопр. хол."),
        ("Critical", "Crit", "Крит"),
        ("Defences", "Defence", "Защита"),
        ("Delirium", "Delirium", "Делириум"),
        ("Fire", "Fire", "Огонь"),
        ("FireResist", "Fire res", "Сопр. огн."),
        ("Horror", "Horror", "Ужас"),
        ("Hysteria", "Hysteria", "Истерия"),
        ("Insanity", "Insanity", "Безумие"),
        ("Life", "Life", "Жизнь"),
        ("Lightning", "Lightning", "Молния"),
        ("LightningResist", "Light. res", "Сопр. мол."),
        ("Mana", "Mana", "Мана"),
        ("Physical", "Physical", "Физ."),
        ("Rarity", "Rarity", "Редкость"),
        ("Speed", "Speed", "Скорость"),
        ("SpeedCaster", "Cast spd", "Скор. чар"),
    ];
    if let Some(l) = extra_label(lang, |x| x.essences, family) {
        return l;
    }
    FAMILIES
        .iter()
        .find(|(k, _, _)| *k == family)
        .map(|(_, en, ru)| if lang == Language::Ru { *ru } else { *en })
        .unwrap_or(family)
}

#[cfg(test)]
mod lang_tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_table() {
        let tables: Vec<*const Ct> = Language::ALL.iter().map(|l| ct(*l) as *const Ct).collect();
        for (i, l) in Language::ALL.into_iter().enumerate() {
            assert!(!tables[..i].contains(&tables[i]), "{l:?} shares a table");
            if l != Language::En {
                assert_ne!(ct(l).page_subtitle, EN.page_subtitle, "{l:?}");
            }
            if !matches!(l, Language::En | Language::Ru) {
                assert_ne!(class_label("Helmet", l), "Helmets", "{l:?}");
                assert_ne!(tag_label("life", l), "life", "{l:?}");
                assert!(extra(l).is_some(), "{l:?}");
            }
        }
    }
}
