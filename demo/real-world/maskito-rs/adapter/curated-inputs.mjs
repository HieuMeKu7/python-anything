// Prints `python-anything record --inputs` lines (JSONL) for the adapter: the masks Maskito's
// documentation shows, with the values a person types into them and the carets and selections a
// text field has. The generated cases of `record` cover odd params; these cover ordinary use.
//
//   node projects/rust-adapter/curated-inputs.mjs > rust/maskito-rs/curated-inputs.jsonl

const enc = (v) => {
    if (v === undefined) return {$undefined: true};
    if (typeof v === 'bigint') return {$bigint: String(v)};
    if (typeof v === 'number') {
        if (Number.isNaN(v)) return {$num: 'NaN'};
        if (v === Infinity) return {$num: 'Infinity'};
        if (v === -Infinity) return {$num: '-Infinity'};
        if (Object.is(v, -0)) return {$num: '-0'};
        return v;
    }
    if (v instanceof Date) return {$date: Number.isNaN(v.getTime()) ? 'Invalid' : v.toISOString()};
    if (v instanceof RegExp) return {source: v.source, ...(v.flags ? {flags: v.flags} : {})};
    if (Array.isArray(v)) return v.map(enc);
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, enc(x)]));
    return v;
};

const out = [];
const add = (fn, ...args) => out.push(JSON.stringify({fn, args: args.map(enc)}));

/** Carets and selections a field holding `value` can have. */
const selections = (value) => {
    const n = value.length;
    const all = [[n, n], [0, 0], [0, n]];
    if (n >= 2) all.push([1, 1], [n - 1, n - 1], [1, n - 1]);
    if (n >= 4) all.push([2, 3]);
    const seen = new Set();
    return all.filter(([a, b]) => !seen.has(`${a},${b}`) && seen.add(`${a},${b}`));
};

/** What a field shows while `text` is typed into it, one character at a time. */
const typing = (text) => Array.from(text, (_, i) => Array.from(text).slice(0, i + 1).join(''));

const date = (y, m, d, h = 0, mi = 0, s = 0, ms = 0) => new Date(Date.UTC(y, m - 1, d, h, mi, s, ms));

/* Number */

const NUMBER_PARAMS = [
    {},
    {thousandSeparator: ' ', decimalSeparator: ',', maximumFractionDigits: 2},
    {maximumFractionDigits: 2, minimumFractionDigits: 2},
    {min: 0, max: 100},
    {min: -1000, max: 1000, maximumFractionDigits: 2},
    {prefix: '$', maximumFractionDigits: 2},
    {postfix: ' ₽', thousandSeparator: ' '},
    {postfix: '%', min: 0, max: 100, maximumFractionDigits: 1},
    {prefix: '$', negativePattern: 'minusFirst', maximumFractionDigits: 2},
    {thousandSeparator: ',', maximumFractionDigits: 4},
    {thousandSeparator: '', maximumFractionDigits: 3},
    {minusSign: '-', thousandSeparator: '.', decimalSeparator: ','},
    {min: -5n, max: 9007199254740993n},
    {maximumFractionDigits: Infinity, thousandSeparator: ''},
    {decimalSeparator: ',', decimalPseudoSeparators: ['.', 'б']},
    {prefix: '€ ', postfix: ' EUR', maximumFractionDigits: 2, thousandSeparator: ' '},
    {minusSign: '−', minusPseudoSigns: ['-']},
    {prefix: '−', min: -100},
    {prefix: '.', maximumFractionDigits: 2},
    {min: 5, max: 10, maximumFractionDigits: 2},
    {min: 10000},
    {max: -10},
];

const NUMBER_VALUES = [
    '', '0', '1', '12', '123', '1234', '12345', '123456', '1234567', '1234567890123', '-', '-1',
    '−1', '–5', '—5', 'ー5', '-0', '0.', '.5', ',5', '0,5', '1.5', '1,5', '1.55', '1.555',
    '1.5555', '00', '007', '0001.5', '1 000', '1,000', '1.000,5', '12 345,67', 'abc', 'a1b2c3',
    '$100', '-$100', '$-100', '100%', '100 ₽', '１２３', '１２３．４', '9999999999999999',
    '12345678901234567890', '1e5', ' 12 ', '+5', '−0,50', '€ 1 234,50 EUR', '0.000', '.', ',',
    '5б5', '1 000', '1 000',
];

for (const params of NUMBER_PARAMS) {
    const spec = {kind: 'number', params};
    for (const value of NUMBER_VALUES) {
        add('transform', spec, value);
        add('parseNumber', value, params);
        add('parseNumberBigint', value, params);
    }
    for (const value of NUMBER_VALUES.filter((_, i) => i % 3 === 0)) {
        for (const [from, to] of selections(value)) add('transformState', spec, value, from, to);
    }
    add('transformEach', spec, typing('-1234567.891'));
    add('transformEach', spec, typing('1 234,5'));
    add('transformEach', spec, ['1234', '', '-5', '0.50', 'abc', '100']);
    for (const n of [
        0, -0, 1, -1, 1.5, -1.5, 0.1, 0.125, 123.456, 1234567.891, 99.995, 1e21, 1.5e21, -1e21,
        1e-7, 1.5e-7, -1.5e-10, 5e-324, 1.7976931348623157e308, NaN, Infinity, -Infinity,
        9007199254740993n, -12345678901234567890n, 0n, 42n, null,
    ]) {
        add('stringifyNumber', n, params);
    }
}

/* Date */

const DATE_MODES = ['dd/mm', 'dd/mm/yyyy', 'mm/dd', 'mm/dd/yyyy', 'mm/yy', 'mm/yyyy', 'yyyy', 'yyyy/mm', 'yyyy/mm/dd'];

const DATE_PARAMS = [
    ...DATE_MODES.map((mode) => ({mode})),
    {mode: 'dd/mm/yyyy', separator: '.'},
    {mode: 'mm/dd/yyyy', separator: '-'},
    {mode: 'dd/mm/yyyy', min: date(2020, 1, 1), max: date(2025, 12, 31)},
    {mode: 'yyyy/mm/dd', separator: '-', min: date(2000, 2, 29), max: date(2030, 6, 15)},
    {mode: 'mm/yy', separator: '/', min: date(2024, 5, 1)},
];

const DATE_VALUES = [
    '', '1', '12', '123', '1234', '12345', '123456', '1234567', '12345678', '31122024', '29022024',
    '29022023', '00000000', '32132024', '99999999', '01.01.2024', '1/1/2024', '2024', '202412',
    '20241231', '1231', '0', '00', '3', '4', '9', '13', '0101', '0113', 'ab', '１２３４', '12.3',
    '12-03-2024', '31.04.2024', '31/12/1999', '01011900', '0229', '3102',
];

for (const params of DATE_PARAMS) {
    const spec = {kind: 'date', params};
    for (const value of DATE_VALUES) {
        add('transform', spec, value);
        add('parseDate', value, params);
    }
    for (const value of DATE_VALUES.filter((_, i) => i % 4 === 1)) {
        for (const [from, to] of selections(value)) add('transformState', spec, value, from, to);
    }
    add('transformEach', spec, typing('31122024'));
    for (const d of [date(2024, 12, 31), date(2024, 2, 29), date(1999, 1, 1), date(1, 1, 1), date(9999, 12, 31), date(2025, 7, 4, 13, 45), new Date(NaN)]) {
        add('stringifyDate', d, params);
    }
}

/* Date range */

const RANGE_PARAMS = [
    {mode: 'dd/mm/yyyy'},
    {mode: 'mm/dd/yyyy', dateSeparator: '/', rangeSeparator: ' - '},
    {mode: 'dd/mm/yyyy', minLength: {day: 3}, maxLength: {month: 1}},
    {mode: 'dd/mm/yyyy', min: date(2024, 1, 1), max: date(2024, 12, 31)},
    {mode: 'yyyy/mm/dd', dateSeparator: '-'},
    {mode: 'dd/mm', rangeSeparator: '~'},
    {mode: 'mm/yy', minLength: {month: 2}, maxLength: {year: 1}},
];

const RANGE_VALUES = [
    '', '0', '01', '0101', '01012024', '010120243', '0101202431', '01012024311220',
    '0101202431122024', '01.01.2024 – 31.12.2024', '31122024', '3112202401012024', '01.01.2024',
    '01.01.2024 –', '01.01.2024 – ', '010120240501', '01.01.2024 - 05.01.2024', '15012024100120',
    '15.01.2024 – 10.01.2024', '29022023', '01012024010120', '0101202401012024',
];

for (const params of RANGE_PARAMS) {
    const spec = {kind: 'dateRange', params};
    for (const value of RANGE_VALUES) add('transform', spec, value);
    for (const value of RANGE_VALUES.filter((_, i) => i % 3 === 0)) {
        for (const [from, to] of selections(value)) add('transformState', spec, value, from, to);
    }
    add('transformEach', spec, typing('0101202431122024'));
}

/* Date and time */

const DATE_TIME_PARAMS = [
    {dateMode: 'dd/mm/yyyy'},
    {dateMode: 'dd/mm/yyyy', timeMode: 'HH:MM:SS'},
    {dateMode: 'mm/dd/yyyy', timeMode: 'HH:MM AA'},
    {dateMode: 'dd/mm/yyyy', dateTimeSeparator: ' ', timeMode: 'HH:MM:SS.MSS'},
    {dateMode: 'yyyy/mm/dd', dateSeparator: '-', min: date(2020, 1, 1, 8), max: date(2030, 1, 1, 18, 30)},
    {dateMode: 'dd/mm', timeMode: 'HH', dateSeparator: '.'},
    {dateMode: 'mm/yy', timeMode: 'MM:SS', dateTimeSeparator: ' at '},
    {dateMode: 'dd/mm/yyyy', timeMode: 'HH:MM AA', dayPeriod: ['a.m.', 'p.m.'], timeSeparators: [':']},
];

const DATE_TIME_VALUES = [
    '', '0', '01', '0101', '01012024', '010120241', '0101202412', '010120241230', '01.01.2024, 12:30',
    '010120242530', '0101202412305', '01.01.2024, 12:30 PM', '0101202412p', '0101202412a',
    '31122024235959', '31122024235959999', '01.01.2024,', '01.01.2024, ', '3112', '311224', '0102',
    '01.01.2024 12:30', '010120241230am', '010120241230 p.m.', '99999999999999',
];

for (const params of DATE_TIME_PARAMS) {
    const spec = {kind: 'dateTime', params};
    for (const value of DATE_TIME_VALUES) {
        add('transform', spec, value);
        add('parseDateTime', value, params);
    }
    for (const value of DATE_TIME_VALUES.filter((_, i) => i % 4 === 2)) {
        for (const [from, to] of selections(value)) add('transformState', spec, value, from, to);
    }
    add('transformEach', spec, typing('01012024123045'));
    for (const d of [date(2024, 12, 31, 23, 59, 59, 999), date(2024, 1, 1), date(2024, 6, 15, 12, 30), date(2024, 6, 15, 0, 5), new Date(NaN)]) {
        add('stringifyDateTime', d, params);
    }
}

/* Time */

const TIME_MODES = ['HH AA', 'HH:MM AA', 'HH:MM:SS AA', 'HH:MM:SS.MSS AA', 'HH:MM:SS.MSS', 'HH:MM:SS', 'HH:MM', 'HH', 'MM:SS.MSS', 'MM:SS', 'SS.MSS'];

const TIME_PARAMS = [
    ...TIME_MODES.map((mode) => ({mode})),
    {mode: 'HH:MM', timeSegmentMaxValues: {hours: 11}},
    {mode: 'HH:MM', prefix: 'At ', postfix: ' h'},
    {mode: 'HH:MM:SS', separators: ['-', '-']},
    {mode: 'HH:MM AA', dayPeriod: ['a.m.', 'p.m.']},
    {mode: 'MM:SS', timeSegmentMaxValues: {minutes: 99}},
    {mode: 'HH:MM:SS.MSS', timeSegmentMaxValues: {hours: 99, milliseconds: 500}},
    {mode: 'HH AA', postfix: ' o\'clock'},
];

const TIME_VALUES = [
    '', '1', '12', '123', '1234', '12345', '123456', '1234567', '123456789', '2', '3', '25', '99',
    '9', '0', '00', '235959', '12:30', '12:30:45', '12:30:45.678', '1230p', '12a', '12:30 PM',
    '12:30 am', '0000', 'ab', '１２：３０', '12:3', '7', '07', '1259pm', '0000a', '1:2:3', '24',
    '12 PM', 'At 12', '12 h', '999999999',
];

for (const params of TIME_PARAMS) {
    const spec = {kind: 'time', params};
    for (const value of TIME_VALUES) {
        add('transform', spec, value);
        add('parseTime', value, params);
    }
    for (const value of TIME_VALUES.filter((_, i) => i % 4 === 3)) {
        for (const [from, to] of selections(value)) add('transformState', spec, value, from, to);
    }
    add('transformEach', spec, typing('123456789'));
    for (const ms of [0, 1, 999, 1000, 59999, 3600000, 43200000, 45296789, 86399999, 86400000, 90061001, -1, 1.5, NaN, Infinity]) {
        add('stringifyTime', ms, params);
    }
}

/* Pattern */

const d = /\d/;
const PATTERN_PARAMS = [
    {mask: ['+', '7', ' ', '(', d, d, d, ')', ' ', d, d, d, '-', d, d, '-', d, d]},
    {mask: [d, d, d, d, ' ', d, d, d, d, ' ', d, d, d, d, ' ', d, d, d, d], overwriteMode: 'replace'},
    {mask: [d, d, '.', d, d, '.', d, d, d, d]},
    {mask: /^\d+$/},
    {mask: /^[a-z]*$/i},
    {mask: /^\d{0,4}$/},
    {mask: /^[A-Z]{0,3}\d{0,3}$/},
    {mask: /^\+?\d*$/, prefix: '+'},
    {mask: /^\d*$/, postfix: ' kg'},
    {mask: [/[A-Z]/i, /[A-Z]/i, '-', d, d, d], prefix: 'ID: '},
    {mask: [d, d, ':', d, d], postfix: ' h'},
    {mask: /^\d{1,3}(\.\d{0,2})?$/g},
    {mask: [/\d/y, /\d/y, '-', /\d/y]},
];

const PATTERN_VALUES = [
    '', '7', '79', '9161234567', '+7 (916) 123-45-67', 'abc', 'ABC', '12ab34', '１２３', '+79161234567',
    '1234567812345678', '1234 5678 1234 5678', '31122024', '31.12.2024', 'AB123', 'ab-123', '1230',
    '12:30', '100 kg', '+42', '123.456', '1.5', 'x', ' ', '😀12', 'ID: AB-123',
];

for (const params of PATTERN_PARAMS) {
    const spec = {kind: 'pattern', params};
    for (const value of PATTERN_VALUES) add('transform', spec, value);
    for (const value of PATTERN_VALUES.filter((_, i) => i % 3 === 0)) {
        for (const [from, to] of selections(value)) add('transformState', spec, value, from, to);
    }
    add('transformEach', spec, typing('+79161234567'));
    add('transformEach', spec, ['1', '12', '123', '1234', '12345', 'ab12', '']);
}

process.stdout.write(`${out.join('\n')}\n`);
