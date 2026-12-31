//! The Unit Converter plugin: "10 ft in m".

/// (spellings, name shown, factor to the base unit, offset added first)
type Unit = (&'static str, &'static str, f64, f64);

const fn u(names: &'static str, shown: &'static str, factor: f64) -> Unit {
    (names, shown, factor, 0.)
}

/// One list per quantity; the first spelling is the abbreviation.
const QUANTITIES: &[&[Unit]] = &[
    // Length, in metres.
    &[u("m meter metre", "Meter", 1.), u("km kilometer kilometre", "Kilometer", 1000.), u("cm centimeter centimetre", "Centimeter", 0.01), u("mm millimeter millimetre", "Millimeter", 0.001), u("µm um μm micrometer", "Micrometer", 1e-6), u("nm nanometer nanometre", "Nanometer", 1e-9), u("dm decimeter decimetre", "Decimeter", 0.1),
      u("in inch inches \"", "Inch", 0.0254), u("ft foot feet '", "Foot", 0.3048), u("yd yard", "Yard", 0.9144), u("mi mile", "Mile", 1609.344), u("nmi", "NauticalMile", 1852.), u("mil", "Mil", 0.0000254), u("au", "AstronomicalUnit", 149_597_870_700.), u("ly lightyear", "LightYear", 9.460_730_472_580_8e15)],
    // Mass, in grams.
    &[u("g gram gramme", "Gram", 1.), u("kg kilogram kilo", "Kilogram", 1000.), u("mg milligram", "Milligram", 0.001), u("µg ug μg microgram", "Microgram", 1e-6), u("t tonne ton", "Tonne", 1e6), u("lb lbs pound", "Pound", 453.59237), u("oz o.z. o.z ounce", "Ounce", 28.349_523_125), u("st stone", "Stone", 6_350.293_18), u("ct carat", "Carat", 0.2), u("gr grain", "Grain", 0.064_798_91)],
    // Temperature, in kelvin.
    &[("°C c celsius degreecelsius", "DegreeCelsius", 1., 273.15), ("°F f fahrenheit degreefahrenheit", "DegreeFahrenheit", 5. / 9., 459.67), ("K k kelvin", "Kelvin", 1., 0.), ("°R r rankine", "DegreeRankine", 5. / 9., 0.)],
    // Volume, in litres.
    &[u("l L liter litre", "Liter", 1.), u("ml mL milliliter millilitre", "Milliliter", 0.001), u("cl cL centiliter centilitre", "Centiliter", 0.01), u("dl dL deciliter decilitre", "Deciliter", 0.1), u("hl hectoliter hectolitre", "Hectoliter", 100.), u("m³ m3 cubicmeter", "CubicMeter", 1000.), u("cm³ cm3 cc", "CubicCentimeter", 0.001), u("ft³ ft3", "CubicFoot", 28.316_846_592), u("in³ in3", "CubicInch", 0.016_387_064),
      u("gal gallon", "UsGallon", 3.785_411_784), u("impgal", "ImperialGallon", 4.546_09), u("qt quart", "UsQuart", 0.946_352_946), u("pt pint", "UsPint", 0.473_176_473), u("cup", "UsCustomaryCup", 0.236_588_236_5), u("floz", "UsOunce", 0.029_573_529_562_5), u("tbsp tablespoon", "UsTablespoon", 0.014_786_764_781), u("tsp teaspoon", "UsTeaspoon", 0.004_928_921_594)],
    // Area, in square metres.
    &[u("m² sqm m2", "SquareMeter", 1.), u("km² sqkm km2", "SquareKilometer", 1e6), u("cm² sqcm cm2", "SquareCentimeter", 1e-4), u("mm² sqmm mm2", "SquareMillimeter", 1e-6), u("ha hectare", "Hectare", 1e4), u("ac acre", "Acre", 4_046.856_422_4), u("ft² sqft ft2", "SquareFoot", 0.092_903_04), u("in² sqin in2", "SquareInch", 0.000_645_16), u("yd² sqyd yd2", "SquareYard", 0.836_127_36), u("mi² sqmi mi2", "SquareMile", 2_589_988.110_336)],
    // Speed, in metres per second.
    &[u("m/s", "MeterPerSecond", 1.), u("km/h kmh kph", "KilometerPerHour", 1. / 3.6), u("mph mi/h", "MilePerHour", 0.447_04), u("kn kt knot", "Knot", 1852. / 3600.), u("ft/s fps", "FootPerSecond", 0.3048), u("cm/s", "CentimeterPerSecond", 0.01)],
    // Duration, in seconds.
    &[u("s sec second", "Second", 1.), u("ms millisecond", "Millisecond", 0.001), u("µs us μs microsecond", "Microsecond", 1e-6), u("ns nanosecond", "Nanosecond", 1e-9), u("min minute", "Minute", 60.), u("h hr hour", "Hour", 3600.), u("d day", "Day", 86_400.), u("wk week", "Week", 604_800.), u("mo month", "Month30", 2_592_000.), u("y yr year", "Year365", 31_536_000.)],
    // Information, in bytes.
    &[u("B byte", "Byte", 1.), u("b bit", "Bit", 0.125), u("kB KB kilobyte", "Kilobyte", 1e3), u("MB megabyte", "Megabyte", 1e6), u("GB gigabyte", "Gigabyte", 1e9), u("TB terabyte", "Terabyte", 1e12), u("PB petabyte", "Petabyte", 1e15), u("KiB kibibyte", "Kibibyte", 1024.), u("MiB mebibyte", "Mebibyte", 1_048_576.), u("GiB gibibyte", "Gibibyte", 1_073_741_824.), u("TiB tebibyte", "Tebibyte", 1_099_511_627_776.),
      u("kb Kb kilobit", "Kilobit", 125.), u("Mb megabit", "Megabit", 125_000.), u("Gb gigabit", "Gigabit", 125e6), u("Tb terabit", "Terabit", 125e9)],
    // Angle, in degrees.
    &[u("° deg degree", "Degree", 1.), u("rad radian", "Radian", 180. / std::f64::consts::PI), u("grad gon gradian", "Gradian", 0.9), u("rev revolution", "Revolution", 360.), u("arcmin '", "Arcminute", 1. / 60.), u("arcsec", "Arcsecond", 1. / 3600.)],
    // Pressure, in pascals.
    &[u("Pa pascal", "Pascal", 1.), u("hPa hectopascal", "Hectopascal", 100.), u("kPa kilopascal", "Kilopascal", 1e3), u("MPa megapascal", "Megapascal", 1e6), u("mPa millipascal", "Millipascal", 0.001), u("bar", "Bar", 1e5), u("mbar millibar", "Millibar", 100.), u("atm atmosphere", "Atmosphere", 101_325.), u("psi", "PoundForcePerSquareInch", 6_894.757_293_168), u("mmHg", "MillimeterOfMercury", 133.322_387_415), u("torr", "Torr", 101_325. / 760.)],
    // Energy, in joules.
    &[u("J joule", "Joule", 1.), u("kJ kilojoule", "Kilojoule", 1e3), u("MJ megajoule", "Megajoule", 1e6), u("mJ millijoule", "Millijoule", 0.001), u("cal calorie", "Calorie", 4.184), u("kcal kilocalorie", "Kilocalorie", 4184.), u("Wh watthour", "WattHour", 3600.), u("kWh kilowatthour", "KilowattHour", 3.6e6), u("BTU btu", "BritishThermalUnit", 1_055.055_852_62), u("eV electronvolt", "ElectronVolt", 1.602_176_634e-19)],
    // Power, in watts.
    &[u("W watt", "Watt", 1.), u("kW kilowatt", "Kilowatt", 1e3), u("MW megawatt", "Megawatt", 1e6), u("mW milliwatt", "Milliwatt", 0.001), u("GW gigawatt", "Gigawatt", 1e9), u("hp horsepower", "MechanicalHorsepower", 745.699_871_582_270_2), u("PS", "MetricHorsepower", 735.498_75)],
    // Acceleration, in metres per second squared.
    &[u("m/s² m/s2", "MeterPerSecondSquared", 1.), u("g0 gee", "StandardGravity", 9.806_65), u("ft/s² ft/s2", "FootPerSecondSquared", 0.3048)],
];

fn find(list: &[Unit], text: &str) -> Option<Unit> {
    let text = text.trim_start_matches('°');
    // As written first (mb and MB differ), then whatever the case, also in the plural.
    let is = |u: &&Unit, f: &dyn Fn(&str, &str) -> bool| u.0.split(' ').any(|n| f(n.trim_start_matches('°'), text));
    let exact = |a: &str, b: &str| a == b;
    let is_exactly = |u: &Unit, text: &str| u.0.split(' ').any(|n| n == text);
    let loose = |a: &str, b: &str| a.eq_ignore_ascii_case(b) || (a.len() > 3 && b.len() == a.len() + 1 && b.to_ascii_lowercase() == format!("{}s", a.to_ascii_lowercase()));
    // Before another unit the case of the m tells milli from mega: Mm is not mm. Nobody means millibytes.
    let prefixed = text.strip_prefix(['m', 'M']).is_some_and(|rest| !rest.eq_ignore_ascii_case("b") && list.iter().any(|u| is_exactly(u, rest)));
    list.iter().find(|u| is(u, &exact)).or_else(|| list.iter().find(|u| !prefixed && is(u, &loose))).copied()
}

/// (value, unit) for every quantity that has both units. `english` is the dot as decimal separator.
pub fn convert(search: &str, decimal: char) -> Vec<(f64, &'static str)> {
    // "10ft in cm" is "10 ft in cm".
    let search = search.trim();
    let digits = search.find(|c: char| !(c.is_ascii_digit() || c == decimal || c == '-' || c == '+')).unwrap_or(search.len());
    let (number, rest) = search.split_at(digits);
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    let Ok(mut value) = number.replace(decimal, ".").parse::<f64>() else { return vec![] };
    // 1'2" is one foot and two inches.
    let feet;
    if let Some(inches) = words.first().and_then(|w| w.strip_prefix('\'')).filter(|w| !w.is_empty()) {
        let Ok(inches) = inches.trim_end_matches('"').replace(decimal, ".").parse::<f64>() else { return vec![] };
        value += inches / 12. * value.signum();
        feet = "ft";
        words[0] = feet;
    }
    let [from, link, to] = words[..] else { return vec![] };
    if !link.eq_ignore_ascii_case("in") && !link.eq_ignore_ascii_case("to") {
        return vec![];
    }
    QUANTITIES
        .iter()
        .filter_map(|list| {
            let (a, b) = (find(list, from)?, find(list, to)?);
            let base = (value + a.3) * a.2;
            Some((base / b.2 - b.3, b.1))
        })
        .collect()
}

/// Fourteen significant digits, as PowerToys writes them.
pub fn format(v: f64) -> String {
    if v != 0. && (v.abs() >= 1e15 || v.abs() < 1e-6) {
        return format!("{v:E}");
    }
    let whole = if v == 0. { 1 } else { v.abs().log10().floor() as i32 + 1 };
    let s = format!("{v:.*}", (14 - whole).max(0) as usize);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(s: &str) -> Vec<String> {
        convert(s, '.').into_iter().map(|(v, n)| format!("{} {n}", format(v))).collect()
    }

    #[test]
    fn converts() {
        assert_eq!(r("10 ft in m"), ["3.048 Meter"]);
        assert_eq!(r("10ft to cm"), ["304.8 Centimeter"]);
        assert_eq!(r("100 c in f"), ["212 DegreeFahrenheit"]);
        assert_eq!(r("1 MB in kB"), ["1000 Kilobyte"]);
        assert_eq!(r("8 Mb to MB"), ["1 Megabyte"]);
        assert_eq!(r("1 mW in W"), ["0.001 Watt"]);
        assert_eq!(r("1 MW in W"), ["1000000 Watt"]);
        assert_eq!(r("100 mb in gb"), ["0.1 Gigabyte"]);
        assert_eq!(r("100 MPH in KM/H").len(), 1);
        assert!(r("1 Mm in m").is_empty());
        assert_eq!(r("2 miles to km"), ["3.218688 Kilometer"]);
        assert_eq!(r("1'6\" in cm"), ["45.72 Centimeter"]);
        assert_eq!(convert("1,5 km in m", ','), [(1500., "Meter")]);
        assert!(r("10 ft in kg").is_empty() && r("ft in m").is_empty() && r("10 ft m").is_empty());
    }
}
