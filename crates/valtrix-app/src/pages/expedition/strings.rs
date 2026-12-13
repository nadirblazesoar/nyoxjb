// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Expedition page strings (ru / en here, other languages in `strings/`).

use valtrix_core::config::Language;

macro_rules! strings {
    ($($name:ident: $ru:expr, $en:expr;)*) => {
        pub struct Et {
            $(pub $name: &'static str,)*
        }
        pub static RU: Et = Et { $($name: $ru,)* };
        pub static EN: Et = Et { $($name: $en,)* };
    };
}

mod de;
mod es;
mod fr;
mod pl;
mod pt_br;
mod uk;

pub fn et(lang: Language) -> &'static Et {
    match lang {
        Language::Ru => &RU,
        Language::En => &EN,
        Language::Uk => &uk::ET,
        Language::De => &de::ET,
        Language::Fr => &fr::ET,
        Language::Es => &es::ET,
        Language::PtBr => &pt_br::ET,
        Language::Pl => &pl::ET,
    }
}

strings! {
    mechanics: "Механики", "Mechanics";
    title: "Экспедиция", "Expedition";
    subtitle: "Цены наград руноформ прямо в игре и острова, на которые стоит идти.",
        "Runeshape reward prices over the game, and the islands worth going to.";
    prices_title: "Цены наград", "Reward prices";
    prices_on: "Показывать цены наград по клавише", "Show reward prices on a hotkey";
    prices_hotkey: "Клавиша", "Hotkey";
    how: "Откройте в игре панель наград руноформ и нажмите клавишу. Справа от каждой строки появится цена за всё количество, самая дорогая награда выделена зелёным. После прокрутки списка нажмите клавишу ещё раз.",
        "Open the runeshape rewards panel in game and press the hotkey. Every row gets its price for the whole quantity, and the most expensive reward is green. After scrolling the list, press the hotkey again.";
    how_close: "Закрыть: Esc, та же клавиша или клик в любом другом месте.",
        "To close: Esc, the same hotkey, or a click anywhere else.";
    privacy: "Снимок окна игры делается обычным способом Windows, читается на этом компьютере и сразу удаляется: он не сохраняется и никуда не отправляется. По клавише это один снимок на нажатие, с автоматическим показом — около 5 снимков в секунду, пока игра на переднем плане. Если выключено и то и другое, экран не читается.",
        "The game window is captured the ordinary Windows way, read on this PC and dropped at once: the picture is not saved or sent anywhere. The hotkey takes one picture per press; the automatic prices take about 5 per second while the game is in front. With both off, the screen is never read.";
    auto_on: "Показывать цены сразу, как открылась панель",
        "Show prices as soon as the panel opens";
    auto_text: "Без клавиши: цены появляются вместе с панелью, переставляются после прокрутки и исчезают, когда она закрыта. Клавиша прячет их и показывает снова.",
        "No hotkey needed: prices appear with the panel, move to the right rows after scrolling and go away when it is closed. The hotkey hides them and shows them again.";
    area: "Где искать награды",
        "Where to look for rewards";
    area_auto: "Определяется автоматически",
        "Found automatically";
    area_own: "Выбрано вручную",
        "Chosen by hand";
    area_pick: "Выделить вручную",
        "Select by hand";
    area_reset: "Вернуть автоматически",
        "Back to automatic";
    area_hint: "Выделите мышью список наград",
        "Drag a box around the list of rewards";
    area_keys: "Enter — сохранить, Esc — отмена",
        "Enter to save, Esc to cancel";
    no_game: "Окно игры не найдено. Запустите игру и откройте панель наград.",
        "Game window not found. Start the game and open the rewards panel.";
    fullscreen: "Игра должна быть в режиме «Окно без рамки» или «Окно»: поверх полноэкранного режима цены могут не показаться.",
        "The game must run in Windowed Fullscreen or Windowed mode: prices may not show over exclusive fullscreen.";
    langs: "Язык игры определяется сам:",
        "The game language is detected automatically:";
    zh_missing: "Для китайского (традиционного) нужен языковой пакет Windows с распознаванием текста.",
        "Traditional Chinese needs the Windows language pack with text recognition.";
    no_price: "Если рядом со строкой нет цены, её не удалось прочитать или у награды нет рыночной цены: случайные уникальные предметы, камни умений, случайная валюта.",
        "No price beside a row means it could not be read or the reward has no market price: random uniques, skill gems, random currency.";
    rumours_title: "Острова по слухам", "Islands by rumour";
    rumours_text: "Слухи видны у области вод в журнале экспедиции. Сама игра не говорит, какие из них хорошие.",
        "Rumours are shown for an area of the waters on an expedition logbook. The game does not say which ones are good.";
    opinion: "Это мнение игроков из гайдов для 0.5 и 0.5.5. Для 1.0 полного списка пока нет, сила островов могла измениться.",
        "This is player opinion from guides for 0.5 and 0.5.5. There is no full list for 1.0 yet; the islands may have changed.";
    v_best: "Идти первым делом", "Go first";
    v_good: "Хорошо", "Good";
    v_special: "Ради одной цели", "For one purpose";
    v_skip: "Можно пропустить", "Can be skipped";
    i_moor: "Большие останки веризия на 8–10 рун, безупречный расплав",
        "Large verisium remnants with 8–10 runes, Perfect Flux";
    i_jade: "Три босса Маноки, шанс на родовой камень поддержки",
        "Three Manoki bosses, a chance for a lineage support gem";
    i_frigid: "Старая экспедиция с её особой добычей, много боссов",
        "The old Expedition with its own drops, many bosses";
    i_stagnant: "Много жидких эмоций", "Many liquid emotions";
    i_temple: "Босс Утред", "Boss: Uhtred";
    i_craggy: "Редкость добычи, изгнанники-разбойники; хорош с вложениями",
        "Item rarity, rogue exiles; good when juiced";
    i_scorched: "Повышенная редкость добычи; хорош с вложениями",
        "Higher item rarity; good when juiced";
    i_obscure: "Босс Олрот, ключ к высшему боссу", "Boss: Olroth, a pinnacle boss key";
    i_ruins: "Три идола открывают новые острова, добыча небольшая",
        "Three idols open new islands; small return";
    i_castaway: "Только золото: вся добыча превращается в него",
        "Gold only: all drops turn into it";
    i_lush: "Опыт: первый выбор, если нужны уровни",
        "Experience: the top pick if you need levels";
    i_paradise: "Опыт +200–400%, но предметы не падают",
        "Experience +200–400%, but no items drop";
    i_prairie: "Духи азмири усиливают добычу, но часть монстров недоступна",
        "Azmeri spirits raise the loot, but some monsters are out of reach";
    i_shoals: "Золото, больше почти ничего", "Gold and little else";
    i_atoll: "Сейфы: их советуют не открывать",
        "Strongboxes: guides advise not to open them";
    i_zen: "Странствующий торговец", "A travelling merchant";
    i_gully: "Неудобная карта, мало добычи", "Poor layout, little loot";
    i_lake: "Редкие монстры удваиваются отражением", "Rare monsters are mirrored";
    i_jungle: "Босс Медведь", "Boss: Medved";
    i_cliffside: "Босс Ворана", "Boss: Vorana";
    tips_title: "Как фармить", "How to farm it";
    tip_maps: "Карты 15 уровня без табличек: на картах низкого уровня большие и совершенные сферы не падают. Открывайте все сундуки с валютой, а у останков сражайтесь только за дорогую награду.",
        "Tier 15 maps without tablets: greater and perfect orbs do not drop on low tier maps. Open every currency chest; at remnants, fight only for an expensive reward.";
    tip_biome: "Биом на Атласе: вода (скопления узлов), также подходят горы.",
        "Atlas biome: Water (clusters of nodes); Mountain also works.";
    tip_rumours: "Вкладывайтесь в воды, где есть хотя бы 4 слуха о больших экспедициях. Игра показывает не больше трёх за раз; если передвинуть предмет в инвентаре, они меняются.",
        "Invest in waters with at least 4 Grand Expedition rumours. The game shows up to three at a time; moving an item in the inventory draws them again.";
    tip_saga: "Сага Альдура добавляет рун каждой большой экспедиции: её берут при 4 и более. Если их меньше, дешевле Сага Утреда.",
        "Aldur's Saga improves the remnants of every Grand Expedition: use it with 4 or more. With fewer, Uhtred's Saga is the cheaper choice.";
    tip_runes: "Позолоченные руны, которые переходят дальше: сначала Opulent, затем Power, Death, Bond, Time. Не берите Wisdom в одной цепочке с Opulent: останется только та, что выбрана первой.",
        "Gilded runes that carry over: Opulent first, then Power, Death, Bond, Time. Do not take Wisdom in one chain with Opulent: only the one taken first stays.";
    sources: "Источники", "Sources";
    ov_each: "за 1 шт.", "for 1";
    ov_no_price: "цена зависит от предмета", "the price depends on the item";
    ov_close: "Esc: скрыть", "Esc: hide";
    ov_nothing: "Панель наград не найдена. Откройте её в игре и нажмите клавишу ещё раз.",
        "No reward panel found. Open it in game and press the hotkey again.";
}
