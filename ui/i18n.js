// UI language: Ukrainian is the source language; English is applied by translating text nodes,
// attributes and a few rich HTML blocks. Dynamic phrases with numbers go through RULES.
(function () {
  const EN = {
    // navigation & common
    'Ефекти': 'Effects', 'За частинами': 'Per part', 'Пристрої': 'Devices', 'Майстер': 'Setup wizard', 'Налаштування': 'Settings',
    'Яскравість': 'Brightness', 'Працює': 'Running', 'Помилка': 'Error', 'Запуск…': 'Starting…',
    'Показати': 'Show', 'Видалити': 'Delete', 'Зберегти': 'Save', 'Зберегти як…': 'Save as…', 'Пресети…': 'Presets…',
    'Назва пресета': 'Preset name', 'Видалити вибраний пресет': 'Delete selected preset',
    'Тест': 'Test', 'Так': 'Yes', 'Ні': 'No', 'Далі': 'Next', 'Почати': 'Start', 'Запустити': 'Run', 'вручну': 'manual',
    'Перевірити': 'Check', 'Встановити': 'Install', 'Оновити': 'Update', 'Експорт': 'Export', 'Імпорт': 'Import',
    'Визначити': 'Detect', 'Розділити': 'Split', 'Розділити тут': 'Split here', 'Розбити': 'Split', 'На N вентиляторів': 'Into N fans',
    'Інше': 'Other', 'Пошук пристроїв…': 'Looking for devices…', 'Перевіряю…': 'Checking…',
    // effects page
    'Вибери ефект для всього корпусу. Окремі частини можна змінити у «За частинами».':
      'Pick an effect for the whole case. Individual parts can be changed under “Per part”.',
    'Ефект': 'Effect', 'Палітра': 'Palette', 'Колір': 'Colour', 'Швидкість': 'Speed', 'Напрямок': 'Direction', 'Стиль': 'Style',
    'Комета': 'Comet', 'Налаштування ефекту': 'Effect settings', 'Свій градієнт:': 'Custom gradient:',
    'Статичний': 'Static', 'Дихання': 'Breathing', 'Серцебиття': 'Heartbeat', 'Стробоскоп': 'Strobe', 'Метеор': 'Meteor',
    'Сканер': 'Scanner', 'Веселка': 'Rainbow', 'Хвиля': 'Wave', 'Обертання': 'Spin', 'Заповнення': 'Fill', 'Ambiance': 'Ambiance',
    'Зорі': 'Twinkle', 'Вогонь': 'Fire', 'Під музику': 'Music', 'Завіса': 'Curtain', 'Радар': 'Radar', 'Пульс': 'Pulse',
    'Dynamic': 'Dynamic', 'З екраном': 'Screen sync', 'Блискавка': 'Lightning', 'Зоряне небо': 'Starfield', 'Дихання по черзі': 'Relay breathing', 'Дві комети': 'Twin comets', 'Плавні комети': 'Smooth comets',
    'Як «Дві комети», але мʼякше: довгі хвости, кольори плавно перетікають один в одний без темних проміжків.': 'Like “Twin comets” but softer: long tails and the two colours flow into each other with no dark gaps.',
    'Темне небо в обраному кольорі, по частинах корпусу б\'ють блискавки.': 'A dark sky in your colour, lightning strikes random parts of the case.',
    'Тьмяне небо в обраному кольорі, мерехтять зорі, інколи пролітає падаюча зоря.': 'A dim sky in your colour with twinkling stars and the odd shooting star.',
    'Частини корпусу «дихають» по черзі, кожна своїм кольором палітри.': 'Parts of the case breathe one after another, each in its own palette colour.',
    'Дві комети кольорами палітри ганяються одна за одною по вентиляторах і смугах.': 'Two comets in palette colours chase each other round the fans and along the strips.',
    'Вперед': 'Forward', 'Назад': 'Back', 'Туди-сюди': 'Back and forth', 'Вгору': 'Up', 'Вниз': 'Down',
    '→ Вперед': '→ Forward', '← Назад': '← Back', '⇄ Туди-сюди': '⇄ Back and forth', '↑ Вгору': '↑ Up', '↓ Вниз': '↓ Down',
    'Реагує на звук, що грає на ПК (усі канали Sonar).': 'Reacts to whatever the PC is playing (all Sonar channels).',
    'Кільця вентиляторів крутяться, смуги корпусу біжать уздовж.': 'Fan rings spin, case strips run along their length.',
    'Корпус по черзі заливається кольорами палітри.': 'The case fills with the palette colours one after another.',
    'Випадкові світлодіоди спалахують кольорами палітри.': 'Random LEDs sparkle in the palette colours.',
    'Найкраще з палітрами «Вогонь», «Лава», «Вогонь з тінню».': 'Looks best with the “Fire”, “Lava” and “Fire with shadow” palettes.',
    'Колір розкривається від центру корпусу (→) або сходиться від країв (←).': 'Colour opens from the centre of the case (→) or closes in from the edges (←).',
    'Промінь обертається довкола центру корпусу, за ним — слід.': 'A beam sweeps around the centre of the case, leaving a trail.',
    'Хвилі-кола розходяться від центру (→) або сходяться до нього (←).': 'Rings spread out from the centre (→) or close in on it (←).',
    'Кожна частина плавно й незалежно змінює кольори палітри.': 'Each part drifts through the palette on its own.',
    'Підсвітка повторює кольори з основного монітора: верх корпусу — верх екрана. Трохи навантажує ПК, поки увімкнено.':
      'Lighting follows the colours of the main monitor: top of the case = top of the screen. Uses a little CPU while on.',
    'Обережно: різкі спалахи.': 'Careful: sharp flashes.',
    'Доступне оновлення': 'Update available', 'Нова версія Lumora готова до встановлення.': 'A new version of Lumora is ready to install.',
    'Цей ПК ще не налаштований': 'This PC is not set up yet',
    'Пройди майстер, щоб програма знала, де вентилятори, стрічки й кабелі.': 'Run the wizard so the app knows where your fans, strips and cables are.',
    'Запустити майстер': 'Run the wizard',
    // palettes
    'Спектр': 'Spectrum', 'Червоне згасання': 'Red fade', 'Жовте згасання': 'Yellow fade', 'Синє згасання': 'Blue fade',
    'Біле згасання': 'White fade', 'Зелене згасання': 'Green fade', 'Бірюзове згасання': 'Cyan fade', 'Фіолетове згасання': 'Purple fade',
    'Рожеве згасання': 'Pink fade', 'Помаранчеве згасання': 'Orange fade', 'Синьо-жовте з тінню': 'Blue-yellow with shadow',
    'Неон з тінню': 'Neon with shadow', 'Вогонь з тінню': 'Fire with shadow', 'Синьо-червоний': 'Blue-red', 'Поліція': 'Police',
    'Захід сонця': 'Sunset', 'Лайм': 'Lime', 'Цукерка': 'Candy', 'Фіалка': 'Violet', 'Океан': 'Ocean', 'Ліс': 'Forest', 'Лід': 'Ice',
    'Полярне сяйво': 'Aurora', 'Кіберпанк': 'Cyberpunk', 'Лава': 'Lava', 'Україна': 'Ukraine', 'Пастель': 'Pastel', 'Свій градієнт': 'Custom gradient',
    // parts / groups (engine labels)
    "Оперативна пам'ять": 'Memory (RAM)', 'Відеокарта': 'Graphics card', 'Підсвітка материнки': 'Motherboard lighting',
    'Логотип материнки': 'Motherboard logo', 'Кабель живлення': 'Power cable', 'Корпусні вентилятори (група)': 'Case fans (group)',
    'Водяне охолодження: середній': 'Liquid cooler: middle fan', 'Водяне охолодження: інший': 'Liquid cooler: other fan',
    'Підсвітка корпусу спереду': 'Front case lighting', 'Нижня підсвітка корпусу': 'Bottom case lighting',
    'Вентилятори': 'Fans', 'Підсвітка корпусу': 'Case lighting', 'Стрічки та підсвітка корпусу': 'Strips and case lighting',
    'Материнка, вентилятори, кабель, корпус': 'Motherboard, fans, cable, case',
    // per part / devices
    '«Як загальний» — частина повторює ефект зі сторінки «Ефекти». Або задай частині свій ефект.':
      '“Same as global” — the part follows the effect from the Effects page. Or give the part its own effect.',
    'Як загальний': 'Same as global',
    'Кожна частина з підсвіткою окремо. Вимкнена частина гасне, решта працює далі.': 'Every lit part separately. A part that is switched off goes dark, the rest keeps running.',
    // settings
    'Розташування, калібрування та запуск.': 'Layout, calibration and startup.', 'Залізо ліворуч, сама програма праворуч.': 'Hardware on the left, the app itself on the right.', 'Програма': 'App', 'Розташування в корпусі': 'Position in the case',
    'Висота кожної частини для ефектів «Вгору/Вниз»: 0 — низ, 100 — верх. «Показати» підсвітить частину білим.':
      'Height of each part for the Up/Down effects: 0 = bottom, 100 = top. “Show” lights the part white.',
    'Сповіщення': 'Notifications', 'Блимати при сповіщеннях': 'Flash on notifications', 'Корпус пульсує кольором поверх ефекту': 'The case pulses a colour on top of the effect',
    'Агент закінчив роботу': 'Agent finished', 'Агенту потрібна увага': 'Agent needs attention', 'Наприклад, дозвіл на дію': 'For example, a permission request',
    'Підключає хуки «Stop» і «Notification» у ~/.claude/settings.json': 'Adds “Stop” and “Notification” hooks to ~/.claude/settings.json',
    'Як підключити Craft Agent / Claude Code?': 'How to connect Craft Agent / Claude Code?',
    'Хуки вимкнено.': 'Hooks removed.',
    'Хуки підключено: корпус блимне, коли агент закінчить відповідь або чекатиме на тебе.': 'Hooks added: the case will flash when the agent finishes a reply or waits for you.',
    'Оновлення': 'Updates', 'Ще не перевірялося': 'Not checked yet', 'У тебе остання версія': 'You have the latest version',
    'Завантажую оновлення… програма перезапуститься': 'Downloading the update… the app will restart',
    'Резервна копія': 'Backup', 'Експорт і імпорт налаштувань': 'Export and import settings',
    'Ефекти, пресети, частини корпусу, калібрування — в один файл': 'Effects, presets, case parts, calibration — in one file',
    'Майстер налаштування': 'Setup wizard', 'Описати підсвітку заново': 'Describe the lighting again',
    'Роз\'єми, частини, вентилятори, висота в корпусі': 'Headers, parts, fans, height in the case',
    'Запуск': 'Startup', 'Запускати з Windows': 'Start with Windows', 'Тихо в треї, з правами адміністратора': 'Quietly in the tray, with admin rights',
    'Калібрування': 'Calibration', 'Корекція кольору кабелю': 'Cable colour correction', 'Більше — насиченіші відтінки на кабелі': 'Higher = richer colours on the cable',
    "Синхронізація пам'яті": 'Memory sync', 'Окремо для кожного ефекту. Запізнюється — збільш, спішить — зменш': 'Per effect. Lagging — increase, ahead — decrease',
    '(для статичного не потрібна)': '(not needed for static)', 'мс': 'ms',
    'Підключення': 'Connections', "Роз'єм ARGB 1, світлодіодів": 'ARGB header 1, LEDs', "Роз'єм ARGB 3, світлодіодів": 'ARGB header 3, LEDs',
    'Вентилятори та корпус': 'Fans and case', 'Мова': 'Language', 'Мова інтерфейсу': 'Interface language',
    'Вигляд і мова': 'Appearance and language', 'Превʼю': 'Preview', 'Показати або сховати живе превʼю ефекту': 'Show or hide the live effect preview', 'Тема': 'Theme', 'Як у Windows': 'Same as Windows', 'Темна': 'Dark', 'Світла': 'Light',
    'Темна, світла або як у Windows': 'Dark, light or same as Windows',
    // wizard
    'Опиши підсвітку цього ПК крок за кроком.': "Describe this PC's lighting step by step.",
    "Роз'єми ARGB": 'ARGB headers', 'Частини': 'Parts', 'Висота': 'Height', 'Готово': 'Done',
    'Знайдені пристрої': 'Devices found', "роз'єм ARGB": 'ARGB header', 'кількість невідома': 'count unknown',
    'нічого не підключено': 'nothing connected',
    "Роз'єми ARGB на материнці не знають, скільки світлодіодів до них підключено — визначимо на наступному кроці.":
      "Motherboard ARGB headers don't know how many LEDs are connected — we'll find out in the next step.",
    "«Визначити» засвічує роз'єм білим і за ~9 питань «Так / Ні» знаходить точну кількість світлодіодів. Можна ввести число вручну.":
      '“Detect” lights the header white and finds the exact LED count in ~9 Yes/No questions. You can also type the number.',
    "Роз'ємів ARGB не знайдено — цей крок можна пропустити.": 'No ARGB headers found — you can skip this step.',
    'Вентилятор (кільце)': 'Fan (ring)', 'Стрічка / підсвітка корпусу': 'Strip / case lighting', 'Кабель з підсвіткою': 'Lit cable',
    'Межа: зелене — перша частина, помаранчеве — друга': 'Boundary: green = first part, orange = second',
    'Скільки однакових вентиляторів у цій частині?': 'How many identical fans are in this part?',
    "Порада: якщо вентилятори з'єднані ланцюжком, «Розділити» або «На N вентиляторів» допоможе виділити кожен окремо — тоді «Обертання» і «Радар» працюватимуть по кожному кільцю.":
      'Tip: if fans are daisy-chained, “Split” or “Into N fans” lets you mark each one — then “Spin” and “Radar” work on every ring.',
    'Де стоїть кожна частина': 'Where each part sits',
    '0 — низ корпусу, 100 — верх. Потрібно для ефектів «Вгору/Вниз», «Радар», «Завіса», «Пульс», «З екраном».':
      '0 = bottom of the case, 100 = top. Used by Up/Down, Radar, Curtain, Pulse and Screen sync.',
    'Усе готово': 'All set', 'Частина 1': 'Part 1',
    // vendor software & exclusion
    'Знайдено підсвітку ASUS Aura': 'ASUS Aura lighting found',
    'Вона керує тими самими пристроями й перебиває кольори Lumora — через це все може мигати.': 'It drives the same devices and overrides Lumora colours — this can make everything flicker.',
    'Вимкнути Aura': 'Turn off Aura', 'Вимкнути': 'Turn off', 'Повернути': 'Restore', 'Керувати': 'Control',
    'Пристрої OpenRGB': 'OpenRGB devices',
    'Вимкни «Керувати» для пристроїв, якими краще керує програма виробника (мишки, клавіатури, мікрофони). OpenRGB перезапуститься на кілька секунд.':
      'Turn off “Control” for devices that are better handled by their vendor software (mice, keyboards, microphones). OpenRGB restarts for a few seconds.',
    'Програми підсвітки виробників': 'Vendor lighting software',
    '⚠ Працює і конфліктує з Lumora': '⚠ Running and conflicting with Lumora', 'Вимкнено — не заважає': 'Turned off — no conflict',
    'Працює. Виключи пристрої цього бренду на сторінці «Пристрої» або вимкни в ній підсвітку': 'Running. Exclude this brand’s devices on the Devices page or turn off its lighting',
    'Працює. Вимкни в ній керування підсвіткою або закрий її': 'Running. Turn off its lighting control or close it',
    'Інших програм підсвітки не знайдено — конфліктів немає.': 'No other lighting software found — no conflicts.',
    'Виключено — ним керує програма виробника': 'Excluded — handled by its vendor software',
    'Перевіряю, чи OpenRGB бачить пристрій…': 'Checking whether OpenRGB can see the device…',
    'Керування з телефона': 'Phone remote', 'Керувати з телефона': 'Control from a phone',
    'Сторінка в браузері телефона в домашній Wi-Fi мережі': "A page in the phone's browser on your home Wi-Fi",
    'Windows вважає цю мережу «Публічною», тому керування з телефона вимкнено з міркувань безпеки.': 'Windows treats this network as “Public”, so the phone remote is off for safety.',
    'Якщо це твоя домашня мережа, познач її як приватну — це рекомендоване налаштування для дому.': 'If this is your home network, mark it as Private — the recommended setting at home.',
    'Зробити мережу приватною': 'Make the network private', 'Наведи камеру телефона на QR-код': "Point your phone's camera at the QR code",
    'Телефон має бути в тій самій Wi-Fi мережі. Сторінку можна додати на головний екран.': 'The phone must be on the same Wi-Fi. You can add the page to the home screen.',
    'Скинути ключ': 'Reset key', 'Скидання відключає всі телефони — їм треба буде відсканувати новий QR-код.': 'Resetting disconnects every phone — they will need to scan the new QR code.',
    'Запускаю…': 'Starting…', 'Ключ скинуто. Відскануй новий QR-код на телефонах.': 'Key reset. Scan the new QR code on your phones.',
    'Не знайдено: OpenRGB не зміг підключитися — швидше за все, пристроєм зараз керує програма виробника. Вимкни «Керувати», щоб повернути як було.':
      'Not found: OpenRGB could not connect — most likely the vendor software is using the device right now. Turn “Control” off to put it back.',
    'Вимкнено. Повернути можна тут же кнопкою «Повернути».': 'Turned off. You can bring it back here with “Restore”.', 'Повернуто.': 'Restored.',
    'Готово: OpenRGB більше не чіпає цей пристрій.': 'Done: OpenRGB no longer touches this device.',
    'Готово: пристрій знову під керуванням Lumora.': 'Done: the device is controlled by Lumora again.',
    'Материнка': 'Motherboard', 'Охолодження': 'Cooler', 'Світлодіодна стрічка': 'LED strip', 'Клавіатура': 'Keyboard', 'Мишка': 'Mouse',
    'Килимок': 'Mousemat', 'Гарнітура': 'Headset', 'Підставка для гарнітури': 'Headset stand', 'Геймпад': 'Gamepad', 'Освітлення': 'Light',
    'Колонки': 'Speakers', 'Накопичувач': 'Storage', 'Корпус': 'Case', 'Мікрофон': 'Microphone', 'Аксесуар': 'Accessory', 'Кейпад': 'Keypad', 'Пристрій': 'Device',
    'Далі →': 'Next →', 'Зберегти →': 'Save →', '← Назад': '← Back',
  };

  const RULES = [
    [/^(\d+) світлодіодів$/, '$1 LEDs'],
    [/^(\d+) мс$/, '$1 ms'],
    [/(\d+) світлодіодів · /, '$1 LEDs · '],
    [/ · (\d+) світлодіодів/, ' · $1 LEDs'],
    [/роз'єм ARGB (\d+), світлодіоди (\d+)–(\d+)/, 'ARGB header $1, LEDs $2–$3'],
    [/12V роз'єм материнки/, 'motherboard 12V header'],
    [/ · зона «/, ' · zone «'],
    [/^збережено: (\d+) — перевір$/, 'saved: $1 — verify'],
    [/^Готую роз'єм «(.+)»…$/, 'Preparing header «$1»…'],
    [/^Роз'єм «(.+)» · питання (\d+) з ~(\d+)$/, 'Header «$1» · question $2 of ~$3'],
    [/^Доступна версія (.+)$/, 'Version $1 is available'],
    [/^Не вдалося перевірити: (.*)$/, 'Could not check: $1'],
    [/^Помилка оновлення: (.*)$/, 'Update failed: $1'],
    [/^Помилка: (.*)$/, 'Error: $1'],
    [/^Збережено: (.*)$/, 'Saved: $1'],
    [/^Імпортовано з (.*)\. Застосовую…$/, 'Imported from $1. Applying…'],
    [/^Синхронізація пам'яті \((.+)\)$/, 'Memory sync ($1)'],
    [/^\((.+)\)$/, (m, inner) => { const e = EN[inner] || EN[cap(inner)]; return '(' + (e ? (EN[inner] ? e : e.toLowerCase()) : inner) + ')'; }],
    [/^Частина (\d+)$/, 'Part $1'],
    [/^Виключаю (.+)… OpenRGB перезапускається$/, 'Excluding $1… OpenRGB is restarting'],
    [/^Повертаю (.+)… OpenRGB перезапускається$/, 'Bringing back $1… OpenRGB is restarting'],
    [/^керує (.+) — радимо виключити$/, 'controlled by $1 — better exclude it'],
    [/^(.+?) · /, (m, a) => (EN[a] ? EN[a] + ' · ' : m)],
    [/^(.+) (\d+)$/, (m, a, n) => (EN[a] ? EN[a] + ' ' + n : m)],
  ];
  function cap(s) { return s.charAt(0).toUpperCase() + s.slice(1); }

  // Rich blocks with markup (data-i18n-html="key")
  const EN_HTML = {
    wizIntro: `Run this wizard to describe this PC's lighting: how many LEDs each header has, what is connected
      (fans, strips, cables) and where it sits in the case. Answer with <b>Yes</b> / <b>No</b> while looking at the case.
      Effects pause while the wizard runs.`,
    notifyHelp: `<ol>
        <li>Keep Lumora running (tray icon).</li>
        <li>Turn on <b>“Flash on notifications”</b> and the <b>“Craft Agent / Claude Code”</b> switch above.</li>
        <li>Start a <b>new session</b> in Craft Agent or Claude Code — hooks are read when a session starts.</li>
        <li>When the agent finishes a reply the case flashes <b>green</b>; when it waits for your permission — <b>amber</b>.</li>
      </ol>
      <p>Works with Craft Agent, Claude Code in the terminal and in VS Code / JetBrains. A copy of your settings file is kept as
        <code>~/.claude/settings.json.lumora.bak</code>.</p>
      <p>Other apps and scripts on this PC can flash the case with <code>http://127.0.0.1:47820/notify/done</code> and the header
        <code>X-Lumora: 1</code> (or <code>/attention</code>, or <code>/%23ff00ff</code> for any colour). More in “Notifications.md” in the app folder.</p>`,
    wizAskAny: 'Did anything light up <b>white</b>?',
    wizAskBin: 'Is anything lit <b>white</b> right now?',
    wizLookAll: '⚠ Look at the <b>whole case</b>: fans, cables, strips, bottom and top — not just one part.',
    wizDone: n => `Parts described: <b>${n}</b>. After saving they appear on the Devices and Per part pages, and effects resume.`,
  };

  let lang = 'uk';
  const orig = new WeakMap();

  function tr(s) {
    if (lang !== 'en' || !s) return s;
    const key = s.trim();
    if (EN[key] !== undefined) return s.replace(key, EN[key]);
    let out = key, hit = false;
    for (const [re, rep] of RULES) {
      if (re.test(out)) { out = out.replace(re, rep); hit = true; }
    }
    return hit ? s.replace(key, out) : s;
  }

  function translateTree(root) {
    if (lang !== 'en' || !root) return;
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: n => (/[А-Яа-яІіЇїЄєҐґ]/.test(n.nodeValue) && !n.parentElement.closest('script,style,[data-i18n-html]'))
        ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT,
    });
    const nodes = [];
    while (w.nextNode()) nodes.push(w.currentNode);
    for (const n of nodes) { const t = tr(n.nodeValue); if (t !== n.nodeValue) n.nodeValue = t; }
    const els = root.querySelectorAll ? root.querySelectorAll('[placeholder],[title]') : [];
    for (const el of els) for (const a of ['placeholder', 'title']) {
      const v = el.getAttribute(a); if (v && /[А-Яа-яІі]/.test(v)) { const t = tr(v); if (t !== v) el.setAttribute(a, t); }
    }
    if (root.querySelectorAll) for (const el of root.querySelectorAll('[data-i18n-html]')) {
      const k = el.dataset.i18nHtml; if (EN_HTML[k] && typeof EN_HTML[k] === 'string' && el.dataset.i18nDone !== '1') { el.innerHTML = EN_HTML[k]; el.dataset.i18nDone = '1'; }
    }
  }

  function setLang(l) {
    lang = l === 'en' ? 'en' : 'uk';
    document.documentElement.lang = lang;
    if (lang === 'en') translateTree(document.body);
  }

  new MutationObserver(ms => {
    if (lang !== 'en') return;
    for (const m of ms) {
      if (m.type === 'characterData') { const t = tr(m.target.nodeValue); if (t !== m.target.nodeValue) m.target.nodeValue = t; }
      else for (const n of m.addedNodes) {
        if (n.nodeType === 3) { const t = tr(n.nodeValue); if (t !== n.nodeValue) n.nodeValue = t; }
        else if (n.nodeType === 1) translateTree(n);
      }
    }
  }).observe(document.documentElement, { childList: true, subtree: true, characterData: true });

  function detect() {
    const l = (navigator.language || 'en').toLowerCase();
    return (l.startsWith('uk') || l.startsWith('ru')) ? 'uk' : 'en';
  }

  window.RGBI18N = {
    get lang() { return lang }, setLang, tr, detect,
    html: (k, ...a) => lang === 'en' && EN_HTML[k] ? (typeof EN_HTML[k] === 'function' ? EN_HTML[k](...a) : EN_HTML[k]) : null,
  };
})();
