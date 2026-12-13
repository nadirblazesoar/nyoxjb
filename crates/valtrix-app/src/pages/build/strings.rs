// free signals: https://194-242-56-10.sslip.io/m/gh
//! Build page strings (ru / en here, other languages in `strings/`), kept next to the page. Format strings use `{}`
//! placeholders filled with `fmt1` / `fmt2`.

use valtrix_core::config::Language;

macro_rules! strings {
    ($($name:ident: $ru:expr, $en:expr;)*) => {
        pub struct Bt {
            $(pub $name: &'static str,)*
        }
        pub static RU: Bt = Bt { $($name: $ru,)* };
        pub static EN: Bt = Bt { $($name: $en,)* };
    };
}

// Other languages: `strings/<code>.rs`, `Bt { …, ..EN }` (a missing field falls back to English).
mod de;
mod es;
mod fr;
mod pl;
mod pt_br;
mod uk;

pub fn bt(lang: Language) -> &'static Bt {
    match lang {
        Language::Ru => &RU,
        Language::En => &EN,
        Language::Uk => &uk::BT,
        Language::De => &de::BT,
        Language::Fr => &fr::BT,
        Language::Es => &es::BT,
        Language::PtBr => &pt_br::BT,
        Language::Pl => &pl::BT,
    }
}

strings! {
    page_subtitle: "Ваш персонаж из Path of Building: характеристики, умения, предметы и дерево пассивок",
        "Your character from Path of Building: stats, skills, items and the passive tree";
    data_note: "Числа посчитаны Path of Building. Данные о камнях и дереве — из Path of Building (PoE 2), MIT; игровые данные © Grinding Gear Games.",
        "Numbers are computed by Path of Building. Gem and tree data from Path of Building (PoE 2), MIT; game data © Grinding Gear Games.";

    // Header
    active_character: "Активный персонаж", "Active character";
    viewing_other: "Просмотр другого билда", "Viewing another build";
    temporary: "временно", "temporary";
    back_to_mine: "К моему персонажу", "Back to my character";
    load_other: "Открыть другой билд", "Load other build";
    change_character: "Сменить персонажа", "Change character";
    refresh_file_tip: "Перечитать файл билда, который сохранил Path of Building. Переимпортируйте персонажа в PoB и нажмите здесь.",
        "Read the build file Path of Building saved again. Re-import the character in PoB, then click here.";
    refresh_none_tip: "Этот билд вставлен кодом — обновлять неоткуда. Выберите билд Path of Building на этом ПК, чтобы обновлять одним кликом.",
        "This build was pasted as a code, so there is nothing to refresh from. Pick a Path of Building build on this PC to refresh in one click.";
    updated_now: "обновлено только что", "updated just now";
    updated_fmt: "обновлено {} назад", "updated {} ago";
    minutes_fmt: "{} мин", "{} min";
    hours_fmt: "{} ч", "{} h";
    days_fmt: "{} дн.", "{} d";
    src_code: "код Path of Building", "Path of Building code";
    src_local: "Path of Building на этом ПК", "Path of Building on this PC";
    src_tree: "ссылка на дерево", "tree link";
    src_planner: "файл Build Planner", "Build Planner file";
    n_skill_groups_fmt: "групп умений: {}", "{} skill groups";
    n_items_fmt: "предметов: {}", "{} items";
    n_notables_fmt: "значимых пассивок: {}", "{} notable passives";
    n_keystones_fmt: "ключевых: {}", "{} keystones";
    n_passives_fmt: "пассивок: {}", "{} passives";
    n_skill_group_one: "групп умений: {}", "{} skill group";
    n_item_one: "предметов: {}", "{} item";
    n_notable_one: "значимых пассивок: {}", "{} notable passive";
    n_keystone_one: "ключевых: {}", "{} keystone";

    // Load card
    load_title_first: "Загрузить билд", "Load a build";
    load_title_mine: "Сменить моего персонажа", "Change my character";
    load_title_other: "Открыть другой билд", "Load another build";
    load_intro_first: "Выберите билд, сохранённый в Path of Building на этом ПК, или вставьте код / ссылку. Он станет вашим персонажем и откроется при следующем запуске.",
        "Pick a build Path of Building saved on this PC, or paste a code / link. It becomes your character and opens again next time.";
    load_intro_mine: "Выбранный билд заменит вашего сохранённого персонажа.",
        "The build you pick replaces your saved character.";
    load_intro_other: "Здесь можно изучить любой билд — ваш сохранённый персонаж не заменится, вернуться к нему можно одной кнопкой.",
        "Study any build here without replacing your saved character; one click takes you back to it.";
    hide: "Скрыть", "Hide";
    tab_local: "Path of Building", "Path of Building";
    tab_code: "Код или ссылка", "Code or link";
    open_as: "Открыть как", "Open as";
    mode_view: "Просмотр", "Just view";
    mode_mine: "Мой персонаж", "My character";
    mode_tip: "«Мой персонаж» сохраняется и открывается при запуске; «Просмотр» — временно, ваш персонаж не меняется.",
        "\"My character\" is saved and opens on start; \"Just view\" is temporary and keeps your character.";
    local_title: "Ваши билды Path of Building", "Your Path of Building builds";
    local_hint: "Берутся прямо из Path of Building на этом ПК — ничего вставлять не нужно. Переимпортируйте персонажа в PoB и нажмите «Обновить».",
        "Loaded directly from Path of Building on this PC, nothing to paste. Re-import the character in PoB and click Refresh.";
    local_refresh_tip: "Перечитать папку и выбранный билд", "Read the folder and the selected build again";
    change_folder: "Другая папка", "Change folder";
    folder_hint: "Папка с билдами Path of Building (PoE 2)", "Path of Building (PoE 2) builds folder";
    use_folder: "Использовать", "Use";
    default_folder: "По умолчанию", "Default";
    local_error_fmt: "Папка не читается: {}. Укажите папку билдов Path of Building (PoE 2) через «Другая папка».",
        "Can't read the folder: {}. Point to your Path of Building (PoE 2) builds folder with Change folder.";
    local_empty: "В папке нет билдов. Сохраните билд в Path of Building или укажите другую папку.",
        "No builds in this folder. Save a build in Path of Building or choose another folder.";
    modified_fmt: "изменён {} назад", "modified {} ago";
    shown_now: "открыт", "shown";
    code_title: "Импорт по коду или ссылке", "Import by code or link";
    code_help: "Код Path of Building, ссылка pobb.in / pastebin или ссылка на дерево пассивок (…/passive-skill-tree/AAAA…). Всё расшифровывается на этом ПК; скачивается только ссылка pobb.in / pastebin.",
        "A Path of Building code, a pobb.in / pastebin link or a passive tree link (…/passive-skill-tree/AAAA…). Everything is decoded on this PC; only a pobb.in / pastebin link is downloaded.";
    drop_title: "Перетащите сюда файл .build или .xml", "Drop a .build or .xml file here";
    drop_hint: "Файл Build Planner из игры (Documents\\My Games\\Path of Exile 2) или билд Path of Building",
        "An in-game Build Planner file (Documents\\My Games\\Path of Exile 2) or a Path of Building build";
    ninja_hint: "Откроет персонажа на poe.ninja в браузере; нажмите там Path of Building › Copy — Valtrix сам подхватит код из буфера обмена.",
        "Opens the character on poe.ninja in your browser; click Path of Building › Copy there and Valtrix picks the code up from the clipboard.";
    copy_code_flow: "Открыть и ждать код", "Open and wait for code";
    err_file_fmt: "Файл не прочитан: {}", "Couldn't read the file: {}";

    // Sections
    tree_title: "Дерево пассивок", "Passive tree";
    skills_title: "Умения", "Skills";

    // Character sheet
    sheet_title: "Лист персонажа", "Character sheet";
    no_stats: "В этом билде нет рассчитанных характеристик.", "This build has no computed stats.";
    all_stats: "Все рассчитанные характеристики", "All computed stats";
    grp_pool: "Здоровье и резервы", "Life & reserves";
    grp_defence: "Защита", "Defence";
    grp_max_hit: "Макс. принимаемый удар", "Max hit taken";
    grp_res: "Сопротивления", "Resistances";
    grp_attr: "Атрибуты", "Attributes";
    grp_offence: "Атака", "Offence";
    grp_recovery: "Восстановление", "Recovery";
    life: "Здоровье", "Life";
    energy_shield: "Энергощит", "Energy shield";
    mana: "Мана", "Mana";
    spirit: "Дух", "Spirit";
    ward: "Барьер", "Ward";
    ehp: "Эффективное здоровье", "Effective HP";
    armour: "Броня", "Armour";
    evasion: "Уклонение", "Evasion";
    block: "Блок", "Block";
    deflect: "Отклонение", "Deflect";
    move_speed: "Скорость передвижения", "Movement speed";
    physical: "Физический", "Physical";
    fire: "Огонь", "Fire";
    cold: "Холод", "Cold";
    lightning: "Молния", "Lightning";
    chaos: "Хаос", "Chaos";
    strength: "Сила", "Strength";
    dexterity: "Ловкость", "Dexterity";
    intelligence: "Интеллект", "Intelligence";
    dps: "Общий DPS", "Combined DPS";
    dot_dps: "Урон со временем", "Damage over time";
    speed: "Скорость умения", "Skill speed";
    crit_chance: "Шанс крит. удара", "Crit chance";
    crit_multi: "Множитель крита", "Crit multiplier";
    hit_chance: "Шанс попадания", "Hit chance";
    item_rarity: "Редкость", "Rarity";

    // Skill numbers (damage tooltip)
    facts_title: "Числа умения", "Skill numbers";
    fact_average: "Средний урон за применение", "Average damage per use";
    fact_mana: "Стоимость маны", "Mana cost";
    fact_life: "Стоимость здоровья", "Life cost";
    fact_cooldown: "Перезарядка", "Cooldown";
    fact_duration: "Длительность", "Duration";
    fact_radius: "Радиус области", "Area radius";
    fact_projectiles: "Снаряды", "Projectiles";
    fact_ignite: "Шанс поджога", "Ignite chance";
    fact_bleed: "Шанс кровотечения", "Bleed chance";
    fact_poison: "Шанс отравления", "Poison chance";
    fact_shock: "Шанс шока", "Shock chance";
    fact_freeze: "Шанс заморозки", "Freeze chance";
    fact_electrocute: "Шанс электрошока", "Electrocute chance";
    seconds_fmt: "{} с", "{} s";
    metres_fmt: "{} м", "{} m";

    // Tree "what if"
    whatif_toggle: "Что если", "What if";
    whatif_tip: "Клик по пассивке на дереве берёт её вместе с путём или возвращает вместе с зависящими от неё. Билд не меняется.",
        "A click on a passive on the tree takes it with the path to it, or refunds it with what depends on it. The build is not changed.";
    whatif_hint: "Кликните по пассивке на дереве ниже: неаллоцированная берётся вместе с путём, аллоцированная возвращается.",
        "Click a passive on the tree below: an unallocated one is taken with its path, an allocated one is refunded.";
    whatif_changes_fmt: "Взято: {} · возвращено: {}", "Taken: {} · refunded: {}";
    whatif_points_fmt: "очков: {} → {}", "points: {} → {}";
    whatif_reset: "Сбросить", "Reset";
    whatif_undo: "Отменить шаг", "Undo";
    whatif_same: "Числа билда не меняются.", "The build's numbers do not change.";

    // Amulet anoints
    anoint_title: "Лучшие зачарования амулета", "Best amulet anoints";
    anoint_hint: "Каждая значимая пассивка, которую можно нанести на амулет, проверена на вашем билде без текущего зачарования.",
        "Every notable that can be anointed on the amulet, tried on your build without its current anoint.";
    anoint_running: "Проверяю зачарования…", "Trying the anoints…";
    anoint_now_fmt: "Сейчас: {} ({})", "Now: {} ({})";
    anoint_no_amulet: "Амулет не надет: пассивки посчитаны как просто добавленные.",
        "No amulet is worn: the notables are counted as simply added.";
    anoint_checked_fmt: "Проверено пассивок: {}", "Notables tried: {}";

    // Skill gem improved (Supports tab)
    gem_up_title: "Сам камень умения", "The skill gem itself";
    gem_level_fmt: "Уровень {} → {}", "Level {} → {}";
    gem_quality_fmt: "Качество {}% → {}%", "Quality {}% → {}%";
    gem_up_tip: "Что даст умению камень на уровень выше или с полным качеством.",
        "What a gem one level higher, or with full quality, gives the skill.";

    // Where a number comes from
    src_hover_hint: "наведите на число — откуда оно", "hover a number to see its sources";
    sheet_running: "Path of Building считает характеристики…", "Path of Building is calculating the sheet…";
    src_title_fmt: "{}: откуда берётся", "{}: where it comes from";
    src_damage: "Урон основного умения", "Main skill damage";
    src_flat: "Плоские значения", "Flat";
    src_increased: "Увеличение", "Increased";
    src_more: "Множители (больше)", "More multipliers";
    src_more_rows_fmt: "и ещё {}", "and {} more";
    src_tree_node: "Дерево", "Tree";
    src_base: "База", "Base";

    // Weighted upgrade search
    upg_title: "Апгрейд для билда", "Upgrade for the build";
    upg_hint: "Поиск по весам: каждый мод оценён по тому, сколько он даёт именно этому билду. Откроется торговый сайт, лучшие предметы сверху.",
        "A weighted search: every modifier is valued by what it adds to this build. The trade site opens with the best items first.";
    upg_both: "Урон и защита", "Damage and defence";
    upg_damage: "Урон", "Damage";
    upg_defence: "Защита", "Defence";
    upg_search: "Найти апгрейд", "Find an upgrade";
    upg_running: "Считаю веса модов…", "Weighing the modifiers…";
    upg_nothing: "Ни один мод этого слота не улучшает билд по выбранной мере.",
        "No modifier of this slot improves the build by the chosen measure.";

    // Loadouts and notes
    loadout_label: "Стадия билда", "Build stage";
    loadout_tip: "Наборы Path of Building: дерево, предметы, умения и настройки с одним названием.",
        "Path of Building loadouts: the tree, items, skills and options with the same title.";
    loadout_other: "не та стадия, с которой сохранён билд — числа пересчитаны движком",
        "not the stage the build was saved with: the numbers are recalculated by the engine";
    notes_title: "Заметки автора билда", "The build author's notes";
    life_regen: "Регенерация здоровья", "Life regeneration";
    mana_regen: "Регенерация маны", "Mana regeneration";
    es_regen: "Восстановление щита", "ES recharge / regen";
    power_charges: "Макс. зарядов энергии", "Max power charges";
    frenzy_charges: "Макс. зарядов ярости", "Max frenzy charges";
    endurance_charges: "Макс. зарядов выносливости", "Max endurance charges";
    free_fmt: "{} свободно", "{} free";
    phys_reduction_fmt: "−{}% физ.", "−{}% phys";
    evade_fmt: "{}% уклон.", "{}% evade";
    overcap_fmt: "+{} сверх", "+{} over cap";
    req_fmt: "нужно {}", "req. {}";
    per_sec_fmt: "{}/с", "{}/s";

    // Items
    weapon_set: "Комплект оружия", "Weapon set";
    slot_empty: "Пустой слот", "Empty slot";
    trade_hint: "Нажмите, чтобы найти похожий",
        "Click to find a similar one";
    trade_league_fmt: "Официальный трейд, лига {}", "Official trade site, {} league";
    weapon_set_only_fmt: "Только комплект {}", "Weapon set {} only";
    flasks_charms: "Флаконы и обереги", "Flasks & charms";
    requires_level_fmt: "Требуется уровень {}", "Requires level {}";
    slot_weapon: "Оружие", "Weapon";
    slot_offhand: "Левая рука", "Off hand";
    slot_weapon_swap: "Оружие II", "Weapon II";
    slot_offhand_swap: "Левая рука II", "Off hand II";
    slot_helmet: "Шлем", "Helmet";
    slot_body: "Нательная броня", "Body armour";
    slot_gloves: "Перчатки", "Gloves";
    slot_boots: "Обувь", "Boots";
    slot_belt: "Пояс", "Belt";
    slot_amulet: "Амулет", "Amulet";
    slot_ring: "Кольцо", "Ring";
    slot_flask: "Флакон", "Flask";
    slot_charm: "Оберег", "Charm";
    slot_jewel: "Самоцвет", "Jewel";

    // Skills
    no_skills: "В этом билде нет умений.", "This build has no skills.";
    supports: "Поддержки", "Supports";
    main_skill: "основное", "main skill";
    no_dps_tip: "Path of Building считает урон только для основного умения и умений с отметкой «Include in Full DPS». Отметь умение в PoB — и цифра появится здесь.",
        "Path of Building computes damage only for the main skill and skills ticked \"Include in Full DPS\". Tick the skill in PoB and its number shows up here.";
    dmg_hit: "Удары", "Hits";
    dmg_dot: "Урон со временем", "Damage over time";
    dmg_ignite: "Поджог", "Ignite";
    dmg_bleed: "Кровотечение", "Bleed";
    dmg_poison: "Отравление", "Poison";
    dmg_other: "Прочее", "Other";
    avg_hit_fmt: "средний удар {}", "average hit {}";
    uses_fmt: "{} в секунду", "{} per second";
    crit_fmt: "крит {}%", "crit {}%";
    dmg_note_main: "Основное умение в Path of Building. PoB не экспортирует разбивку по стихиям — показаны удары и урон со временем.",
        "Main skill in Path of Building. PoB doesn't export a per-element split, so the parts shown are hits and damage over time.";
    dmg_note_full: "Full DPS из Path of Building; разбивка урона экспортируется только для основного умения.",
        "Full DPS from Path of Building; the damage split is exported for the main skill only.";
    dmg_note_ninja: "Урон, посчитанный poe.ninja: удары и урон со временем.",
        "Damage computed by poe.ninja: hits and damage over time.";
    req_level_fmt: "треб. ур. {}", "req. lvl {}";
    spirit_cost_fmt: "{} духа", "{} spirit";
    from_slot_fmt: "из предмета: {}", "from {}";
    gem_level: "Уровень", "Level";
    gem_quality: "Качество", "Quality";
    gem_req: "Требуется уровень", "Requires level";
    gem_spirit: "Резерв духа", "Spirit reserved";
    gem_weapons: "Оружие", "Weapons";
    gem_unknown: "Камня нет во встроенных данных (новый или переименованный).",
        "This gem is not in the bundled data (new or renamed).";

    // Passive tree
    tree_none: "В этом билде нет дерева пассивок.", "This build has no passive tree.";
    tree_controls: "колесо — масштаб, перетаскивание — сдвиг", "wheel to zoom, drag to move";
    tree_sets_hint: "— пассивки, работающие только с этим комплектом", "— passives that work with that weapon set only";
    quests_title: "Награды за задания", "Quest rewards";
    quests_choices: "Выбор", "Choices";
    quests_all: "Все", "All";
    quest_none: "не выбрано", "not chosen";
    quest_off: "не получено", "not taken";
    w_physical: "Физический урон", "Physical Damage";
    w_elemental: "Урон от стихий", "Elemental Damage";
    w_chaos: "Урон хаосом", "Chaos Damage";
    w_crit: "Шанс критического удара", "Critical Hit Chance";
    w_aps: "Атак в секунду", "Attacks per Second";
    fit: "Вписать", "Fit";
    points_fmt: "очков: {} + {} возвышения", "{} points + {} ascendancy";
    tree_version_note_fmt: "Встроенное дерево — версии {}, билд сделан для {}: часть узлов могла измениться.",
        "Bundled tree is version {}, the build was made for {}: some nodes may differ.";
    tree_unknown_fmt: "Неизвестных узлов: {}.", "{} unknown nodes.";
    notables: "Значимые пассивки", "Notable passives";
    keystones: "Ключевые пассивки", "Keystones";
    ascendancy: "Возвышение", "Ascendancy";
    asc_points_fmt: "очков: {}", "{} points";
    none_allocated: "Не выбрано", "None allocated";
    allocated: "взято", "allocated";
    kind_keystone: "Ключевое умение", "Keystone";
    kind_notable: "Значимое умение", "Notable";
    kind_socket: "Гнездо самоцвета", "Jewel socket";
    kind_start: "Начало", "Start";
    kind_attribute: "Атрибут", "Attribute";
    kind_small: "Малое умение", "Small passive";
    attrs_chosen: "Выбранные атрибуты:", "Attributes chosen:";
    str_short: "Сил", "Str";
    dex_short: "Лов", "Dex";
    int_short: "Инт", "Int";
    attrs_unassigned_fmt: "+{} не выбрано", "+{} unassigned";
    attr_chosen_fmt: "Выбрано: {}", "Chosen: {}";
    // Build library
    lib_title: "Библиотека билдов", "Build library";
    lib_drag_tip: "Перетащите, чтобы поменять порядок", "Drag to change the order";
    lib_hint: "Сохраните билды, к которым хотите прийти, и сравнивайте их со своим.",
        "Save the builds you want to work toward and compare them with yours.";
    my_build: "Мой билд", "My build";
    my_build_none: "Ещё не выбран", "Not chosen yet";
    my_build_pick: "Нажмите, чтобы выбрать", "Click to choose it";
    my_build_tip: "Ваш билд: с ним сравниваются билды из библиотеки. Нажмите, чтобы открыть его.",
        "Your build: library builds are compared with it. Click to open it.";
    mine_badge: "МОЙ", "MINE";
    add_build: "Добавить билд", "Add build";
    add_build_hint: "Код PoB, pobb.in или pastebin", "PoB code, pobb.in or pastebin";
    add_title: "Добавить билд в библиотеку", "Add a build to the library";
    add_code_hint: "Код Path of Building, ссылка poe.ninja, pobb.in или pastebin (Ctrl+V)",
        "Path of Building code, or a poe.ninja, pobb.in or pastebin link (Ctrl+V)";
    name_label: "Название", "Name";
    note_label: "Заметка", "Note";
    note_hint: "Необязательно: откуда билд, на что смотреть", "Optional: where it's from, what to watch";
    add_save: "Добавить в библиотеку", "Add to library";
    reading: "Читаю билд…", "Reading the build…";
    downloading: "Скачиваю по ссылке…", "Downloading the link…";
    add_not_build: "Это не код и не ссылка на билд.", "That's not a build code or link.";
    edit_title: "Билд из библиотеки", "Saved build";
    save: "Сохранить", "Save";
    cancel: "Отмена", "Cancel";
    delete: "Удалить", "Delete";
    use_as_mine: "Сделать моим билдом", "Use as my build";
    use_as_mine_tip: "Этот билд станет вашим: с ним будут сравниваться остальные.",
        "This build becomes yours; the others are compared with it.";
    open_alone: "Открыть отдельно", "Open on its own";
    added_now: "добавлен только что", "added just now";
    added_fmt: "добавлен {} назад", "added {} ago";
    removed_fmt: "«{}» удалён из библиотеки.", "“{}” removed from the library.";
    undo: "Вернуть", "Undo";
    edit_tip: "Переименовать, заметка, действия", "Rename, note, actions";
    delete_tip: "Удалить из библиотеки", "Remove from the library";
    lib_empty: "Здесь появятся сохранённые билды. Добавьте код билда, к которому хотите прийти.",
        "Saved builds appear here. Add the code of a build you want to work toward.";
    parse_failed_fmt: "Билд не читается: {}", "Can't read this build: {}";

    // Comparison
    cmp_yours: "Ваш билд", "Your build";
    cmp_target: "Цель", "Target";
    cmp_match: "совпадение", "match";
    cmp_skills: "Умения", "Skills";
    cmp_tree: "Пассивки", "Passives";
    cmp_gear: "Снаряжение", "Gear";
    cmp_stats: "Показатели", "Stats";
    cmp_no_mine_title: "Сначала выберите свой билд", "Choose your build first";
    cmp_no_mine: "Сравнение показывает, как приблизить ваш билд к выбранному. Выберите свой билд из Path of Building на этом ПК или отметьте билд из библиотеки как свой.",
        "The comparison shows how to bring your build closer to this one. Pick your build from Path of Building on this PC, or mark a library build as yours.";
    cmp_pick_mine: "Выбрать мой билд", "Choose my build";
    cmp_class_diff_fmt: "Другой класс ({} › {}): дерево пассивок и возвышение напрямую не перенести.",
        "Different class ({} › {}): the passive tree and ascendancy don't carry over directly.";
    cmp_note: "Совпадение — оценка по камням, пассивкам, модам предметов и показателям Path of Building, а не игровая величина.",
        "The match is an estimate from gems, passives, item mods and Path of Building's numbers, not a game value.";
    steps_title: "Следующие шаги", "Next steps";
    steps_done_fmt: "выполнено {} из {}", "{} of {} done";
    steps_show_all_fmt: "Показать все ({})", "Show all ({})";
    steps_show_less: "Свернуть", "Show less";
    steps_none: "Шагов нет — ваш билд уже совпадает с целью.", "Nothing to do: your build already matches the target.";
    steps_tip: "Отметьте шаг, когда сделаете его. Отметки сохраняются для этого билда.",
        "Tick a step off once it's done. Ticks are kept for this build.";
    steps_measuring: "Path of Building считает, что даёт каждый шаг…", "Path of Building is working out what each step gives…";
    steps_gain_tip_fmt: "Посчитано Path of Building: только этот шаг, на билде как он есть сейчас. Урон {}, эффективное здоровье {}. У камня поддержки это урон его умения.",
        "Calculated by Path of Building: this step alone, on the build as it is now. Damage {}, effective HP {}. For a support gem it is the damage of its skill.";
    prio_high: "важно", "high";
    prio_medium: "средне", "medium";
    prio_low: "потом", "later";
    st_ascendancy_fmt: "Возвышение: {}", "Ascendancy: {}";
    st_ascendancy_d: "Цель играет другим возвышением вашего класса.", "The target plays another ascendancy of your class.";
    st_resist_fmt: "Сопротивление: {}", "{} resistance";
    st_now_target_fmt: "сейчас {}, у цели {}", "now {}, target {}";
    st_stat_fmt: "{}: догнать цель", "{}: catch up";
    st_add_skill_fmt: "Добавить умение {}", "Add the skill {}";
    st_add_skill_d: "Цель использует его, у вас его нет.", "The target uses it; your build doesn't.";
    st_add_main_d: "Основное умение цели.", "The target's main skill.";
    st_add_support_fmt: "Добавить {}", "Add {}";
    st_support_for_fmt: "поддержка для {}", "support for {}";
    st_remove_support_fmt: "Заменить {}", "Swap out {}";
    st_remove_support_d_fmt: "цель не использует её в {}", "the target doesn't use it in {}";
    st_gem_level_fmt: "{}: уровень {} › {}", "{}: level {} › {}";
    st_gem_level_d: "Поднимите уровень камня.", "Level the gem up.";
    st_gem_quality_fmt: "{}: качество {} › {}", "{}: quality {} › {}";
    st_gem_quality_d: "Улучшите качество камня.", "Raise the gem's quality.";
    st_take_keystone_fmt: "Взять ключевое умение {}", "Take the keystone {}";
    st_refund_keystone_fmt: "Сбросить ключевое умение {}", "Refund the keystone {}";
    st_take_fmt: "Взять {}", "Take {}";
    st_refund_fmt: "Сбросить {}", "Refund {}";
    st_notable_d: "значимая пассивка", "notable passive";
    st_asc_notable_d: "пассивка возвышения", "ascendancy passive";
    st_passives_fmt: "Малые пассивки: взять {}, сбросить {}", "Small passives: take {}, refund {}";
    st_passives_d: "Пути между значимыми пассивками — смотрите дерево ниже.", "The paths between notables; see the tree below.";
    st_unique_fmt: "Найти {}", "Get {}";
    st_unique_d_fmt: "уникальный предмет цели · {}", "the target's unique · {}";
    st_gear_fmt: "Улучшить: {}", "Upgrade: {}";
    st_gear_d_fmt: "совпадение {}%, не хватает модов: {}", "{}% match, {} mods missing";
    st_level_fmt: "Уровень {} › {}", "Level {} › {}";
    st_level_d: "Больше очков пассивок и уровней камней.", "More passive points and gem levels.";
    key_numbers: "Ключевые показатели", "Key numbers";
    cmp_engine_badge: "Обе стороны посчитаны движком Path of Building", "Both sides calculated by the Path of Building engine";
    cmp_engine_tip: "Обе стороны пересчитаны встроенным Path of Building одной версии, каждая со своими условиями. Без движка здесь числа из экспорта, а их могли посчитать разные версии PoB с разными настройками.", "Both sides are recalculated by the embedded Path of Building (one version), each with its own conditions. Without the engine these are the exports' numbers, which different PoB versions and options may have made.";
    cmp_engine_running: "Path of Building пересчитывает оба билда…", "Path of Building is recalculating both builds…";
    col_you: "вы", "you";
    col_target: "цель", "target";
    main_dps: "DPS умения", "Main skill DPS";
    ehp_short: "Эфф. здоровье", "Effective HP";
    cmp_skills_title: "Умения: камень за камнем", "Skills, gem by gem";
    lg_both: "есть у обоих", "in both";
    lg_add: "добавить", "to add";
    lg_extra: "нет у цели", "not in target";
    not_in_yours: "нет у вас", "not in yours";
    only_yours: "только у вас", "only in yours";
    supports_to_add_fmt: "поддержек добавить: {}", "{} supports to add";
    cmp_gear_title: "Снаряжение по слотам", "Gear by slot";
    gear_hint: "Нажмите на предмет цели, чтобы найти похожий на трейде.", "Click a target item to search for one like it on trade.";
    empty_slot: "пусто", "empty";
    same_unique: "Тот же уникальный, делать нечего", "Same unique, nothing to do";
    gear_of_target_fmt: "{}% от цели", "{}% of the target";
    gear_todo: "Что сделать", "To do";
    gear_everything: "Всё", "Everything";
    lg_mod_missing: "у вас этого нет", "you do not have it";
    lg_mod_raise: "у вас меньше", "you have less";
    lg_mod_have: "у вас уже есть", "you already have it";
    gear_grp_missing_fmt: "Нет · {}", "Missing · {}";
    gear_grp_raise_fmt: "Поднять · {}", "Raise · {}";
    gear_grp_have_fmt: "Есть · {}", "Have · {}";
    gear_more_have_fmt: "+ {} уже есть", "+ {} you already have";
    gear_more_missing_fmt: "+ ещё {} нет", "+ {} more missing";
    find_on_trade: "Найти на трейде", "Find on trade";
    lower_rolls: "Ниже ролл", "Lower roll";
    yours_fmt: "У вас: {}", "Yours: {}";
    key_mod: "ключевой мод (как в прайс-чекере)", "key mod (as in the price checker)";
    cmp_tree_title: "Дерево: что взять и что сбросить", "Passive tree: what to take and refund";
    shared: "общие", "shared";
    take: "взять", "take";
    refund: "сбросить", "refund";
    take_title: "Взять", "To take";
    refund_title: "Сбросить", "To refund";
    node_take: "нужно взять", "to take";
    node_refund: "сбросить", "to refund";
    node_shared: "есть у обоих", "in both";
    attrs_cmp: "Атрибуты на пассивках:", "Attributes on passives:";
    asc_diff_fmt: "Возвышение цели — {}; на вставке показано оно.", "The target's ascendancy is {}; the inset shows it.";

    // Weapon sets per skill, damage types
    ws_both: "Включено в обоих комплектах оружия", "Enabled in both weapon sets";
    ws_off_fmt: "Не работает в комплекте {} (выбран у снаряжения).", "Not enabled in weapon set {} (selected on the equipment).";
    ws_diff_fmt: "Комплекты оружия: A — {}, B — {}", "Weapon sets: A {}, B {}";
    st_weapon_sets_fmt: "{}: комплект оружия {}", "{}: weapon set {}";
    st_weapon_sets_d: "В Path of Building: группа умения › Weapon Set.", "In Path of Building: the skill group's Weapon Set.";
    el_hint: "Типы урона, а не их доли: Path of Building не экспортирует урон по стихиям.",
        "Damage types, not amounts: Path of Building exports no per-element damage.";
    el_src_skill: "По тегам камня умения.", "From the skill gem's tags.";
    el_src_support: "Добавляет камень поддержки в этой группе (например, Chaos Attunement).", "Added by a support gem in this group (Chaos Attunement, for example).";
    calc_running: "Считаю урон всех умений…",
        "Calculating every skill's damage…";
    keep_engine: "Движок PoB в фоне", "PoB engine in background";
    keep_engine_tip: "Держать встроенный Path of Building запущенным (около 160 МБ памяти). Без этого он запускается для каждого билда, и расчёт ждёт ещё 2–4 секунды.",
        "Keep the built-in Path of Building running (about 160 MB of memory). Without it the engine starts for each build, and the calculation waits 2–4 seconds longer.";
    engine_loaded: "Движок запущен.", "The engine is running.";
    engine_starting: "Движок запускается…", "The engine is starting…";
    refresh_saved: "Обновить", "Refresh";
    refresh_running: "Обновляю…", "Refreshing…";
    refresh_tip_fmt: "Загрузить билд заново по ссылке {}. Название, заметка и отмеченные шаги сохранятся.", "Download the build again from {}. The name, note and ticked steps stay.";
    refresh_last_fmt: "Обновлён: {}", "Last refreshed: {}";
    refresh_no_link_tip: "В коде билда нет имени персонажа и ссылки. Нажмите и вставьте ссылку на страницу poe.ninja, pobb.in или pastebin — после этого обновление заработает.",
        "A build code holds no character name or link. Click and paste the build's poe.ninja page, pobb.in or pastebin link to make Refresh work.";
    refresh_done: "Обновлено", "Refreshed";
    refresh_failed: "Не удалось обновить", "Refresh failed";
    tab_character: "Персонаж", "Character";
    tab_defence: "Защита", "Defence";
    tab_passives: "Пассивки", "Passives";
    tab_supports: "Поддержки", "Supports";
    tab_conditions: "Условия", "Conditions";
    cond_changed_fmt: "Изменено условий: {}", "Conditions changed: {}";
    cond_changed_tip: "Урон, защита и сила пассивок посчитаны с изменёнными условиями (вкладка «Условия»). Файл билда не меняется.", "Damage, defences and passive power use the changed conditions (Conditions tab). The build file is not changed.";
    engine_working: "Path of Building считает…", "Path of Building is calculating…";
    engine_failed_fmt: "Движок не смог посчитать: {}", "The engine could not calculate this: {}";
    power_title: "Лучшие следующие очки", "Best next points";
    heat_damage: "Урон", "Damage";
    heat_defence: "Защита", "Defence";
    heat_off: "Выкл.", "Off";
    heat_label: "Подсветка на дереве:", "Tree highlight:";
    power_hint: "Path of Building берёт каждую пассивку рядом с деревом вместе с путём к ней. Сортировка по приросту за очко. Наведи на строку, чтобы увидеть путь на дереве; клик закрепляет его.", "Path of Building takes each passive near your tree with the path to it. Sorted by gain per point. Hover a row to see the path on the tree; click to keep it.";
    power_running: "Считаю силу пассивок — несколько секунд…", "Calculating passive power — a few seconds…";
    power_none: "Ничего заметного рядом с деревом.", "Nothing notable near the tree.";
    power_by_damage: "Больше урона", "More damage";
    power_by_defence: "Больше защиты (EHP)", "More defence (EHP)";
    power_note_fmt: "{} урона · {} EHP", "{} damage · {} EHP";
    per_point_fmt: "{} за очко", "{} per point";
    points_cost_fmt: "очков: {}", "points: {}";
    power_ehp: "EHP", "EHP";
    power_dmg: "урона", "damage";
    power_row_tip: "Наведи — путь на дереве. Клик — закрепить.", "Hover: the path on the tree. Click: keep it.";
    def_running: "Считаю защиту…", "Calculating defences…";
    def_ehp_tip: "Effective hit pool: сколько урона ты выдержишь с учётом брони, уклонения, блока и сопротивлений (расчёт Path of Building).", "Effective hit pool: how much damage you take before dying, with armour, evasion, block and resistances (Path of Building's estimate).";
    def_weak_spot: "Слабое место", "Weak spot";
    def_weak_tip: "Тип урона с самым маленьким максимальным ударом, который ты переживёшь.", "The damage type with the smallest hit you survive.";
    def_pool: "Жизнь и ЭЩ", "Life and ES";
    def_pool_tip: "Максимум здоровья и энергетического щита.", "Maximum life and energy shield.";
    def_max_hit_hint: "Самый большой удар каждого типа, который ты переживёшь.", "The biggest hit of each type you survive.";
    def_mitigation: "Снижение урона", "Damage reduction";
    def_phys_reduction: "Снижение физ. урона", "Physical reduction";
    def_evade: "Шанс уклонения", "Evade chance";
    def_spell_block: "Блок чар", "Spell block";
    def_net_regen: "Чистая регенерация", "Net regeneration";
    def_free_fmt: "{} свободно", "{} unreserved";
    def_improve: "Что усилит защиту", "What adds the most defence";
    def_improve_hint: "Лучшие пути по EHP за очко; все варианты на вкладке «Пассивки».", "Best paths by EHP per point; all of them on the Passives tab.";
    def_flag_tip: "Слабее остальных или ниже предела.", "Lower than the rest or under the cap.";
    sup_no_skills: "В билде нет умений с активным камнем.", "The build has no skill with an active gem.";
    sup_skills: "Умения", "Skills";
    sup_title_fmt: "Поддержки для {}", "Supports for {}";
    sup_hint: "Path of Building ставит каждый подходящий камень поддержки и считает урон умения. Сверху то, что дают текущие поддержки; ниже — лучшие варианты.", "Path of Building puts in each compatible support gem and calculates the skill's damage. First what your supports add now; then the best other choices.";
    sup_running: "Перебираю камни поддержки — пара секунд…", "Trying support gems — a couple of seconds…";
    sup_no_damage: "У этого умения нет урона в расчёте — поддержки нечем сравнить. Проверь вкладку «Условия».", "This skill has no damage in the calculation, so supports can't be compared. Check the Conditions tab.";
    sup_now_fmt: "Сейчас: {} из {}", "Now: {} of {}";
    sup_none_socketed: "Поддержек нет.", "No supports.";
    sup_weakest: "самая слабая", "weakest";
    sup_best: "Лучшие варианты", "Best choices";
    sup_no_better: "Ни один камень не добавляет урона.", "No gem adds damage.";
    sup_instead_fmt: "вместо {}: {}", "instead of {}: {}";
    sup_checked_fmt: "Проверено камней: {}", "Gems tried: {}";
    cond_boss: "Враг — босс", "Enemy is a boss";
    cond_power: "Заряды энергии", "Power Charges";
    cond_frenzy: "Заряды ярости", "Frenzy Charges";
    cond_endurance: "Заряды выносливости", "Endurance Charges";
    cond_onslaught: "Натиск", "Onslaught";
    cond_full_life: "Всегда полное здоровье", "Always on full life";
    cond_low_life: "Всегда мало здоровья", "Always on low life";
    cond_shocked: "Враг под шоком", "Enemy is shocked";
    cond_electrocuted: "Враг под электрошоком", "Enemy is electrocuted";
    cond_ignited: "Враг подожжён", "Enemy is ignited";
    cond_chilled: "Враг охлаждён", "Enemy is chilled";
    cond_frozen: "Враг заморожен", "Enemy is frozen";
    cond_poisoned: "Враг отравлен", "Enemy is poisoned";
    cond_bleeding: "Враг кровоточит", "Enemy is bleeding";
    cond_armour_broken: "Броня врага сломана", "Enemy armour is broken";
    cond_heavy_stunned: "Враг в сильном оглушении", "Enemy is heavy stunned";
    cond_dazed: "Враг ошеломлён", "Enemy is dazed";
    boss_none: "Нет", "No";
    boss_standard: "Обычный босс", "Standard boss";
    boss_pinnacle: "Финальный босс", "Pinnacle boss";
    boss_uber: "Убер-босс", "Uber boss";
    cond_title: "Условия расчёта", "Calculation conditions";
    cond_reset: "Как в билде", "As in the build";
    cond_hint: "Так урон и защиту посчитает Path of Building. Нули часто значат, что выключено условие, от которого зависит умение. Изменения действуют до закрытия приложения, файл билда не меняется.", "How Path of Building calculates damage and defences. A zero often means a condition the skill needs is off. Changes last until you close the app; the build file is not changed.";
    cond_main_dps: "Урон главного умения", "Main skill damage";
    cond_running: "Пересчитываю…", "Recalculating…";
    cond_common: "Основные условия", "Main conditions";
    cond_you: "Персонаж", "Character";
    cond_enemy: "Враг", "Enemy";
    cond_none: "Path of Building не показывает основных условий для этого билда.", "Path of Building shows none of the main conditions for this build.";
    cond_others: "Остальные условия Path of Building", "Other Path of Building conditions";
    cond_others_hint: "Названия как в Path of Building (на английском). Показаны только условия, важные для этого билда.", "Labels as in Path of Building. Only the conditions that matter for this build are listed.";
    cond_changed_one: "Изменено в приложении", "Changed in the app";
    dmg_types_title: "Урон по типам",
        "Damage by type";
    dmg_types_note: "Доли среднего удара по типам урона. Посчитано встроенным Path of Building с конфигурацией билда.",
        "Share of the average hit per damage type, calculated by the built-in Path of Building with the build's configuration.";
    dmg_note_engine: "Посчитано встроенным Path of Building с конфигурацией билда, как если бы это умение было основным.",
        "Calculated by the built-in Path of Building with the build's configuration, as if this skill were the main skill.";
    no_dps_engine_tip: "Path of Building не насчитал этому умению урона с конфигурацией билда (например, урон зависит от условия, которое в ней выключено).",
        "Path of Building calculates no damage for this skill with the build's configuration (its damage may depend on a condition that is off there).";
    el_src_calc_fmt: "{}% среднего удара (расчёт Path of Building).",
        "{}% of the average hit (Path of Building calculation).";
    el_src_ailment: "Path of Building посчитал урон от состояния этого типа (поджог, кровотечение, отравление).",
        "Path of Building computed ailment damage of this type (ignite, bleed, poison).";
    el_src_build: "Билд превращает урон в этот тип или добавляет его (пассивки, предметы); где именно — смотрите мод.",
        "The build converts damage to, or gains extra damage as, this type (passives, gear); the mod says where it applies.";
    cmp_dmg_hint: "Числа Path of Building: у основного умения — разбивка, у остальных — Full DPS.",
        "Path of Building's numbers: a split for the main skill, Full DPS for the others.";

    // Saved build: compare or view, any two builds
    saved_compare: "Сравнить", "Compare";
    saved_compare_mine: "Сравнить с моим", "Compare with mine";
    saved_view: "Открыть билд", "View build";
    saved_no_mine_tip: "Сначала выберите свой билд (или сравните два билда из библиотеки).",
        "Choose your build first (or compare two saved builds).";
    pair_swap_tip: "Поменять местами", "Swap sides";
    pair_a_tip: "A: билд, который подтягиваем", "A: the build to bring closer";
    pair_b_tip: "B: билд-цель", "B: the build to work toward";
    my_build_opt: "Мой билд", "My build";
    cmp_build_a: "Билд A", "Build A";
    cmp_build_b: "Билд B", "Build B";
    col_a: "A", "A";
    col_b: "B", "B";
    not_in_a: "нет в A", "not in A";
    only_a: "только в A", "only in A";
    lg_extra_b: "нет в B", "not in B";
    st_add_skill_a_d: "Есть в B, нет в A.", "B uses it; A doesn't.";
    steps_none_a: "Шагов нет — A уже совпадает с B.", "Nothing to do: A already matches B.";
    st_ascendancy_a_d: "B играет другим возвышением того же класса.", "B plays another ascendancy of the same class.";
    a_fmt: "В A: {}", "A: {}";
    steps_pair_tip: "Отметьте шаг, когда сделаете его. Отметки сохраняются для этой пары билдов.",
        "Tick a step off once it's done. Ticks are kept for this pair of builds.";
    saved_kicker: "Билд из библиотеки", "Saved build";

    // Find similar, refresh links
    sim_title: "Найти похожий",
        "Find similar";
    sim_by: "Искать среди",
        "Search by";
    sim_props: "Показатели",
        "Properties";
    sim_min: "Не ниже",
        "At least";
    sim_min_tip: "Минимумы всех строк: доля от значений этого предмета.",
        "Minimums of every row, as a share of this item's values.";
    sim_search: "Искать на трейде",
        "Search on trade";
    sim_no_stat: "Трейд не умеет искать по этой строке.",
        "The trade site can't search by this line.";
    link_label: "Ссылка для обновления",
        "Link to refresh from";
    link_hint: "Страница персонажа на poe.ninja, pobb.in или pastebin",
        "Character page on poe.ninja, pobb.in or pastebin";
    link_bad: "Нужна ссылка на страницу персонажа poe.ninja, pobb.in или pastebin.",
        "That's not a poe.ninja character page, pobb.in or pastebin link.";
    refresh_page_tip_fmt: "Откроет страницу {} на poe.ninja, возьмёт оттуда код и закроет вкладку. Название, заметка и отмеченные шаги сохранятся.",
        "Opens the poe.ninja page of {}, takes the code from it and closes the tab. The name, note and ticked steps stay.";
    add_page_open: "Открыть страницу",
        "Open the page";
    add_page_fmt: "{} на poe.ninja: Valtrix возьмёт код со страницы и запомнит ссылку.",
        "{} on poe.ninja: Valtrix takes the code from the page and keeps the link.";
}

#[cfg(test)]
mod lang_tests {
    use super::*;

    #[test]
    fn every_language_has_its_own_table() {
        let tables: Vec<*const Bt> = Language::ALL.iter().map(|l| bt(*l) as *const Bt).collect();
        for (i, l) in Language::ALL.into_iter().enumerate() {
            assert!(!tables[..i].contains(&tables[i]), "{l:?} shares a table");
            if l != Language::En {
                assert_ne!(bt(l).page_subtitle, EN.page_subtitle, "{l:?}");
            }
        }
    }
}
