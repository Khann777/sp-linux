.pragma library

// Числа для человека: 1,5 ГБ, 320 МБ
function size(bytes) {
    const units = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
    let step = 0;
    while (bytes >= 1024 && step < units.length - 1) {
        bytes /= 1024;
        step++;
    }
    return bytes.toFixed(bytes < 10 && step > 2 ? 1 : 0).replace(".", ",") + " " + units[step];
}
function speed(bytes) { return size(bytes) + "/с"; }
function percent(value) { return (value > 0 && value < 1 ? "меньше 1" : Math.round(value)) + "%"; }

// «1 процесс, 2 процесса, 5 процессов»
function count(number, one, few, many) {
    const tens = number % 100, last = number % 10;
    return number + " " + (tens > 10 && tens < 20 ? many : last === 1 ? one : last > 1 && last < 5 ? few : many);
}

// Object.fromEntries в QML нет
function table(pairs) {
    const all = {};
    for (const [key, value] of pairs)
        all[key] = value;
    return all;
}
