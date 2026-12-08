// Etz Chaim: De 10 Sefirot + de verborgen poort Da'at,
// elk diep metafysisch en wiskundig verweven met de 24 hoogdimensionale yantras,
// de 3 Zuilen, de 4 Werelden (Atzilut, Beriah, Yetzirah, Assiah) en de 22 Paden.

export const SEFIROT_POS = {
  keter:    [ 0.00,  0.86],
  chokmah:  [ 0.48,  0.62],
  binah:    [-0.48,  0.62],
  daat:     [ 0.00,  0.42],
  chesed:   [ 0.48,  0.18],
  gevurah:  [-0.48,  0.18],
  tiferet:  [ 0.00, -0.04],
  netzach:  [ 0.48, -0.34],
  hod:      [-0.48, -0.34],
  yesod:    [ 0.00, -0.58],
  malkuth:  [ 0.00, -0.88],
};

// De 22 klassieke paden van de Levensboom (Sefer Yetzirah)
export const PADEN_22 = [
  ['keter', 'chokmah', 'א Alef'],
  ['keter', 'binah', 'ב Bet'],
  ['keter', 'tiferet', 'ג Gimel'],
  ['chokmah', 'binah', 'ד Dalet'],
  ['chokmah', 'tiferet', 'ה He'],
  ['chokmah', 'chesed', 'ו Vav'],
  ['binah', 'tiferet', 'ז Zayin'],
  ['binah', 'gevurah', 'ח Chet'],
  ['chesed', 'gevurah', 'ט Tet'],
  ['chesed', 'tiferet', 'י Yod'],
  ['chesed', 'netzach', 'כ Kaf'],
  ['gevurah', 'tiferet', 'ל Lamed'],
  ['gevurah', 'hod', 'מ Mem'],
  ['tiferet', 'netzach', 'נ Nun'],
  ['tiferet', 'yesod', 'ס Samech'],
  ['tiferet', 'hod', 'ע Ayin'],
  ['netzach', 'hod', 'פ Pe'],
  ['netzach', 'yesod', 'צ Tzadi'],
  ['netzach', 'malkuth', 'ק Qof'],
  ['hod', 'yesod', 'ר Resh'],
  ['hod', 'malkuth', 'ש Shin'],
  ['yesod', 'malkuth', 'ת Tav'],
];

// De Bliksemschicht van Creatie (van Keter naar Malkuth)
export const BLIKSEM_VOLGORDE = [
  'keter', 'chokmah', 'binah', 'daat', 'chesed', 'gevurah', 'tiferet', 'netzach', 'hod', 'yesod', 'malkuth',
];

export const SEFIROT = [
  {
    id: 'keter',
    nummer: 'I',
    naam: 'Keter',
    hebreeuws: 'כתר',
    betekenis: 'De Kroon',
    zuil: 'Middenzuil · Evenwicht',
    wereld: 'Atzilut · Emanatie',
    ziel: 'Yechidah · Eenheid',
    yantraA: 15, // Dertigkroon (8D E8)
    yantraB: 2,  // Nadering (∞D cirkelwording)
    symOrder: 15,
    neuralSeed: 0.11,
    neuralAmt: 0.88,
    sharpMix: 0.16,
    palet: {
      baseCol: [0.0016, 0.0018, 0.0024],
      colA: [0.76, 0.78, 0.86],
      colB: [0.82, 0.66, 0.36],
      colS: [0.92, 0.90, 0.82],
      colCross: [1.0, 0.98, 0.92],
      accent: '#f7f1de',
    },
    kernzin: 'Het stille nulpunt waar het Oneindige (Ein Sof) voor het eerst de wil tot zijn aanraakt.',
    metafysica: 'Keter staat boven denken en vorm: zij is het grensvlak tussen Ayin (het onbenoembare Niets) en Yesh (het bestaande). Daarom heet zij de Kroon, niet het hoofd, want een kroon rust boven het denken. In de 8D E8 Dertigkroon en de oneindige veelhoekgroei van Nadering zie je precies dit geheim: maximale orde die ontstaat zonder geweld, puur door te naderen tot de volmaakte cirkel.',
    designVerweving: 'De 30-voudige E8-kroon vormt het diamanten kroonveld terwijl Nadering vanuit het centrum continu nieuwe zijden laat ontstaan. Het SIREN-veld spiegelt 15-voudige symmetrie zonder ooit de lege kern te vullen.',
  },
  {
    id: 'chokmah',
    nummer: 'II',
    naam: 'Chokmah',
    hebreeuws: 'חכמה',
    betekenis: 'Wijsheid',
    zuil: 'Rechterzuil · Genade',
    wereld: 'Atzilut · Emanatie',
    ziel: 'Chayah · Levend Licht',
    yantraA: 11, // Krulval (∞D Gauss-som bliksem)
    yantraB: 5,  // Vezelkrans (4D Hopf S3)
    symOrder: 8,
    neuralSeed: 0.23,
    neuralAmt: 0.92,
    sharpMix: 0.08,
    palet: {
      baseCol: [0.0014, 0.0020, 0.0038],
      colA: [0.34, 0.62, 0.92],
      colB: [0.68, 0.76, 0.88],
      colS: [0.56, 0.78, 0.96],
      colCross: [0.92, 0.98, 1.0],
      accent: '#9bd8ff',
    },
    kernzin: 'De ondeelbare bliksemflits van oorspronkelijk inzicht, nog voor taal of analyse begint.',
    metafysica: 'Chokmah is het eerste punt (de letter Yod) waarin het hele toekomstige bouwwerk al als zaad aanwezig is. Zij is geen opgeslagen kennis maar de plotselinge helderheid die door het donker slaat. De oneindig-dimensionale Gauss-spiraal van Krulval en de eindeloos in elkaar vloeiende 4D Hopf-cirkels van Vezelkrans verbeelden dat ene ondeelbare inzicht dat zichzelf zonder breuk blijft uitvouwen.',
    designVerweving: 'Krulval trekt de kwadratische bliksemlijn door de 4D Hopf-vezels heen. Op elke kruising ontsteekt het neurale veld sterrenlicht dat de hele constellatie in een fractie van een seconde verbindt.',
  },
  {
    id: 'binah',
    nummer: 'III',
    naam: 'Binah',
    hebreeuws: 'בינה',
    betekenis: 'Begrip',
    zuil: 'Linkerzuil · Strengheid',
    wereld: 'Beriah · Schepping',
    ziel: 'Neshamah · Diepe Adem',
    yantraA: 16, // Binnengewelf (4D 600-cel kathedraal)
    yantraB: 9,  // Vijfwortel (C2 Calabi-Yau 25 glasbladen)
    symOrder: 10,
    neuralSeed: 0.37,
    neuralAmt: 0.90,
    sharpMix: 0.14,
    palet: {
      baseCol: [0.0024, 0.0013, 0.0026],
      colA: [0.58, 0.20, 0.34],
      colB: [0.32, 0.30, 0.66],
      colS: [0.74, 0.42, 0.32],
      colCross: [0.98, 0.80, 0.72],
      accent: '#e8a4b4',
    },
    kernzin: 'Het grote ontvangende gewelf dat de bliksem van wijsheid vertraagt en tot geboorte brengt.',
    metafysica: 'Zonder Binah vervliegt het inzicht van Chokmah onmiddellijk. Binah is de Grote Moeder (Ima) die het punt omsluit, tijd en maat schept, en er een bewoonbare wereld uit bouwt. Daarom paren we de 4D 600-cel kathedraal van Binnengewelf aan de 25 holomorfe Calabi-Yau-bladen van Vijfwortel: diepe, omsluitende architectuur waar licht ruimte en duurzaamheid krijgt.',
    designVerweving: 'Het 600-cel gewelf draagt de doorschuivende Calabi-Yau-glasbladen in diep saturnus-indigo en karmijn. Het 4D-duoprisma weeft ribben als een gotische koepel rond het centrum.',
  },
  {
    id: 'daat',
    nummer: 'Ø',
    naam: "Da'at",
    hebreeuws: 'דעת',
    betekenis: 'De Verborgen Poort',
    zuil: 'Middenzuil · De Afgrond',
    wereld: 'Brug tussen Atzilut & Beriah',
    ziel: 'Directe Aanwezigheid',
    yantraA: 4,  // Alspiegel (H3 cirkelspiegels)
    yantraB: 8,  // Parelsnede (Soddy 3D bolpakking)
    symOrder: 6,
    neuralSeed: 0.51,
    neuralAmt: 0.96,
    sharpMix: 0.08,
    palet: {
      baseCol: [0.0015, 0.0016, 0.0034],
      colA: [0.46, 0.28, 0.78],
      colB: [0.16, 0.56, 0.76],
      colS: [0.72, 0.62, 0.94],
      colCross: [0.92, 0.96, 1.0],
      accent: '#b8a6ff',
    },
    kernzin: 'Geen elfde bezit, maar de transparante afgrond waarin kenner en gekende samenvallen.',
    metafysica: "Da'at verschijnt op de Levensboom als gestippelde cirkel boven de Afgrond: zij is zichtbaar zodra het ego niet langer probeert te grijpen. Waar Chokmah (flits) en Binah (vorm) elkaar in stilte herkennen, opent zich directe kennis. Alspiegel keert binnen- en buitenwereld zonder een enkele kruising om; Parelsnede laat nieuwe werelden als lichtpunten uit het niets opkomen.",
    designVerweving: 'De hyperbolische spiegels van Alspiegel en de Soddy-bollen van Parelsnede raken elkaar uitsluitend in zuivere raakpunten, waar het neurale netwerk parelsnoeren van licht ontsteekt.',
  },
  {
    id: 'chesed',
    nummer: 'IV',
    naam: 'Chesed',
    hebreeuws: 'חסד',
    betekenis: 'Genade & Expansie',
    zuil: 'Rechterzuil · Genade',
    wereld: 'Yetzirah · Vorming',
    ziel: 'Ruach · Uitwaartse Adem',
    yantraA: 13, // Guldendrift (H2 gulden-snede expansie)
    yantraB: 7,  // Breukenbron (Ford-cirkels)
    symOrder: 5,
    neuralSeed: 0.64,
    neuralAmt: 0.88,
    sharpMix: 0.06,
    palet: {
      baseCol: [0.0012, 0.0020, 0.0040],
      colA: [0.16, 0.46, 0.86],
      colB: [0.46, 0.68, 0.92],
      colS: [0.68, 0.82, 0.96],
      colCross: [0.94, 0.98, 1.0],
      accent: '#78bfff',
    },
    kernzin: 'De onvoorwaardelijke stroom die altijd meer ruimte, licht en mogelijkheid schenkt.',
    metafysica: 'Chesed is de eerste kracht in de emotionele en scheppende wereld: pure gulheid, expansie en vertrouwen. In de hyperbolische ruimte van Guldendrift zwellen vijfhoeken op exacte gulden-snede-maat eindeloos naar buiten, terwijl uit één bronpunt in Breukenbron steeds fijnere kussende cirkels opwellen. Zonder maat zou zij alles overstromen; juist daarom ademt zij samen met Gevurah.',
    designVerweving: 'Beide yantras leven in dezelfde hyperbolische schijf en verdichten naar de horizon in diep lapis-blauw en vloeibaar zilver, zonder elkaar ooit te verdringen.',
  },
  {
    id: 'gevurah',
    nummer: 'V',
    naam: 'Gevurah',
    hebreeuws: 'גבורה',
    betekenis: 'Kracht & Onderscheid',
    zuil: 'Linkerzuil · Strengheid',
    wereld: 'Yetzirah · Vorming',
    ziel: 'Ruach · Heilig Vuur',
    yantraA: 20, // Scheefslot (Poncelet lichtketens)
    yantraB: 18, // Vouwvleugel (6D D6 gouden vlakken)
    symOrder: 7,
    neuralSeed: 0.77,
    neuralAmt: 0.90,
    sharpMix: 0.24,
    palet: {
      baseCol: [0.0028, 0.0012, 0.0014],
      colA: [0.84, 0.22, 0.09],
      colB: [0.76, 0.44, 0.12],
      colS: [0.92, 0.38, 0.14],
      colCross: [1.0, 0.88, 0.58],
      accent: '#ff7e56',
    },
    kernzin: 'De moedige begrenzing die het overbodige wegbrandt zodat het wezenlijke blijft staan.',
    metafysica: 'Gevurah is het heilige neen dat elk ja betekenis geeft. Zij is tzimtzum (samentrekking), rechtvaardigheid, vormvastheid en het vuur van de smid. De vlijmscherpe Poncelet-lichtketens van Scheefslot en de 15 roterende gouden vlakken van Vouwvleugel in 6D snijden met chirurgische helderheid door het duister: niets overleeft dat niet draagt.',
    designVerweving: 'Strakke karmijn-vermiljoen stralen snijden door gesmeed goud met een hoger lijncontrast (sharpMix), zodat elk snijpunt als een vonk uit het vuur springt.',
  },
  {
    id: 'tiferet',
    nummer: 'VI',
    naam: 'Tiferet',
    hebreeuws: 'תפארת',
    betekenis: 'Schoonheid & Hart',
    zuil: 'Middenzuil · Evenwicht',
    wereld: 'Yetzirah · Het Zonnehart',
    ziel: 'Ruach · Waarheid (Emet)',
    yantraA: 1,  // Keerwater (T4 9-puntige zonnester)
    yantraB: 12, // Twaalfadem (8D C4 twaalfhoeken)
    symOrder: 9,
    neuralSeed: 0.44,
    neuralAmt: 0.92,
    sharpMix: 0.08,
    palet: {
      baseCol: [0.0022, 0.0018, 0.0012],
      colA: [0.78, 0.44, 0.10],
      colB: [0.68, 0.56, 0.20],
      colS: [0.88, 0.66, 0.26],
      colCross: [1.0, 0.95, 0.76],
      accent: '#f7d57e',
    },
    kernzin: 'Het stralende hart van de Levensboom waar genade en strengheid in waarheid samenkomen.',
    metafysica: 'Tiferet is met acht andere Sefirot verbonden: zij is de zon in het midden van het hele stelsel. In de Kabbala betekent schoonheid nooit uiterlijke opsmuk, maar de zuivere harmonie waarin tegengestelde krachten elkaar opheffen tot helderheid. De 180 starre gouden draden van Keerwater die een levende negenpuntige lichtster weven, versmolten met de 8D snaren van Twaalfadem, tonen die ademende balans.',
    designVerweving: 'Warm Nalicht-zonnegoud straalt vanuit het exacte hart van de Levensboom; alle paden naar Chesed, Gevurah, Keter, Netzach, Hod en Yesod komen hier samen als één levend centrum.',
  },
  {
    id: 'netzach',
    nummer: 'VII',
    naam: 'Netzach',
    hebreeuws: 'נצח',
    betekenis: 'Eeuwigheid & Cadans',
    zuil: 'Rechterzuil · Genade',
    wereld: 'Yetzirah · Levensritme',
    ziel: 'Ruach · Bezield Verlangen',
    yantraA: 22, // Zesadem (T6 Fibonacci-geodeet)
    yantraB: 14, // Drakenroos (9D -> ∞D spiraalroos)
    symOrder: 6,
    neuralSeed: 0.59,
    neuralAmt: 0.92,
    sharpMix: 0.07,
    palet: {
      baseCol: [0.0012, 0.0024, 0.0018],
      colA: [0.16, 0.64, 0.42],
      colB: [0.68, 0.50, 0.16],
      colS: [0.42, 0.76, 0.54],
      colCross: [0.90, 1.0, 0.84],
      accent: '#7ce8b0',
    },
    kernzin: 'De onvermoeibare levensstroom die door ritme, herhaling en toewijding de tijd overwint.',
    metafysica: 'Netzach staat voor muziek, natuurwet, instinctieve veerkracht en de lange adem van scheppen. Waar een enkel moment vervliegt, maakt ritme iets blijvend. De gesloten 12D Fibonacci-geodeet (1, 2, 3, 5, 8, 13) van Zesadem en de organisch ontvouwende 9D Drakenroos dragen exact die eindeloze, nooit stilvallende groei van het levende.',
    designVerweving: 'Smaragdgroene Fibonacci-geodeten vlechten door honinggouden 9D-rooslobben; het neurale veld volgt zesvoudige harmonischen als een zichtbaar polsslagritme.',
  },
  {
    id: 'hod',
    nummer: 'VIII',
    naam: 'Hod',
    hebreeuws: 'הוד',
    betekenis: 'Luister & Resonantie',
    zuil: 'Linkerzuil · Strengheid',
    wereld: 'Yetzirah · Taal & Maat',
    ziel: 'Ruach · Helderheid',
    yantraA: 10, // Einderkeer (RP2 31 grootcirkels)
    yantraB: 24, // Kloofzang (10D spectrale eigenwaarden)
    symOrder: 10,
    neuralSeed: 0.83,
    neuralAmt: 0.86,
    sharpMix: 0.22,
    palet: {
      baseCol: [0.0022, 0.0016, 0.0013],
      colA: [0.80, 0.46, 0.14],
      colB: [0.58, 0.62, 0.70],
      colS: [0.88, 0.64, 0.34],
      colCross: [1.0, 0.92, 0.76],
      accent: '#f5b878',
    },
    kernzin: 'De weerschijn van licht in teken, taal, wiskunde en nederige precisie.',
    metafysica: 'Hod is het broederpaar van Netzach: waar Netzach de opwelling en muziek is, is Hod de partituur, de taal en de echo die het licht teruggeeft. In het Hebreeuws betekent Hod zowel pracht als dankbare erkenning. De projectieve grootcirkels van Einderkeer en de elkaar ontwijkende 10D spectrale tonen van Kloofzang laten zien hoe zuivere structuur resonantie mogelijk maakt.',
    designVerweving: 'Grootcirkels snijden als heldere maatlijnen door de 10D spectrale golven van Kloofzang in warm kwikzilver en amber-oranje.',
  },
  {
    id: 'yesod',
    nummer: 'IX',
    naam: 'Yesod',
    hebreeuws: 'יסוד',
    betekenis: 'Het Fundament',
    zuil: 'Middenzuil · Evenwicht',
    wereld: 'Yetzirah · De Spiegel',
    ziel: 'Nefesh · Droom & Verbinding',
    yantraA: 21, // Splijtoog (koorden-caustiek)
    yantraB: 23, // Spookweef (4D S3 Clifford-tori)
    symOrder: 7,
    neuralSeed: 0.31,
    neuralAmt: 0.94,
    sharpMix: 0.08,
    palet: {
      baseCol: [0.0018, 0.0014, 0.0034],
      colA: [0.48, 0.32, 0.82],
      colB: [0.24, 0.56, 0.82],
      colS: [0.68, 0.52, 0.92],
      colCross: [0.94, 0.90, 1.0],
      accent: '#c5b0ff',
    },
    kernzin: 'De verborgen brandspiegel die alle negen hogere krachten bundelt naar de wereld.',
    metafysica: 'Yesod is het kanaal vlak boven de zichtbare werkelijkheid: verbeelding, onderbewuste patronen, herinnering en verbondenheid. Alles wat in Malkuth verschijnt, is eerst in Yesod geconcentreerd en gespiegeld. Splijtoog bundelt honderden rechte koorden tot één vloeiende lichtcaustiek; Spookweef laat twee 4D Clifford-tori door elkaar glijden zonder elkaar in vier dimensies ooit te raken.',
    designVerweving: 'Maanlicht-violet en diep indigo bundelen zich tot een helder brandpunt in de onderste as van de Boom, als het onzichtbare fundament onder het zichtbare werk.',
  },
  {
    id: 'malkuth',
    nummer: 'X',
    naam: 'Malkuth',
    hebreeuws: 'מלכות',
    betekenis: 'Koninkrijk · Aarde',
    zuil: 'Middenzuil · Belichaming',
    wereld: 'Assiah · Handeling & Materie',
    ziel: 'Nefesh · Belichaamde Ziel',
    yantraA: 3,  // Zeventij (5D in Z7 kristalrooster)
    yantraB: 6,  // Elfvoud (11D fason-ruitbetegeling)
    yantraC: 17, // Wisselhart (4D zelf-duale 24-cel)
    symOrder: 7,
    neuralSeed: 0.91,
    neuralAmt: 0.86,
    sharpMix: 0.14,
    palet: {
      baseCol: [0.0020, 0.0016, 0.0014],
      colA: [0.68, 0.44, 0.16],
      colB: [0.44, 0.52, 0.24],
      colS: [0.76, 0.28, 0.20],
      colCross: [0.98, 0.88, 0.64],
      accent: '#e2be78',
    },
    kernzin: 'De voltooiing in steen, lichaam en daad: Keter is in Malkuth, en Malkuth is in Keter.',
    metafysica: 'Malkuth is het grote geheim van de hele Levensboom. Zij heeft geen eigen licht, maar ontvangt en belichaamt alle negen boven haar in de tastbare wereld. Juist in het concrete werk, het lichaam en dit tegenwoordige uur keert de Kroon terug in zichzelf. De 7D en 11D kristalroosters van Zeventij en Elfvoud geven die aardse betegeling waarin elke fason-verschuiving de hele kosmos weerspiegelt.',
    designVerweving: 'Aard-oker, olijfgoud en diep robijn vormen een 77-voudige moire-kristalvloer met de zelf-duale 24-cel als hoeksteen: het hoogste licht geland in tastbare vorm.',
  },
];

export function vindSefira(id) {
  return SEFIROT.find(s => s.id === id) || SEFIROT[6]; // Tiferet als gouden midden
}

// Bouwt de geometrische Levensboom (Etz Chaim) rechtstreeks als HDR-laag in wereldcoordinaten [-1, 1],
// met de actieve Sefira als stralende kern, haar 22 paden en synaptische stralenkrans!
export function bouwSefiraBoom(actieveId, t, outBuf, { bliksemVoortgang = 1.0, scale = 0.88, weight = 1.0 } = {}) {
  outBuf.segCount = 0;
  outBuf.cirCount = 0;
  const seg = outBuf.segBuf;
  const cir = outBuf.cirBuf;
  let sc = 0, cc = 0;

  const pushSeg = (x1, y1, x2, y2, w) => {
    if (sc >= 12000) return;
    const o = sc * 5;
    seg[o] = x1; seg[o + 1] = y1; seg[o + 2] = x2; seg[o + 3] = y2; seg[o + 4] = w * weight;
    sc++;
  };
  const pushCir = (cx, cy, r, w) => {
    if (cc >= 8000) return;
    const o = cc * 4;
    cir[o] = cx; cir[o + 1] = cy; cir[o + 2] = r; cir[o + 3] = w * weight;
    cc++;
  };

  const ademen = 1 + 0.015 * Math.sin(t * 0.9);
  const pos = id => {
    const p = SEFIROT_POS[id];
    return [p[0] * scale * ademen, p[1] * scale * ademen];
  };

  // 1. De 22 paden van de Levensboom: verbonden paden met de actieve Sefira gloeien helder op!
  for (const [aId, bId] of PADEN_22) {
    const [x1, y1] = pos(aId);
    const [x2, y2] = pos(bId);
    const raaktActief = aId === actieveId || bId === actieveId;
    const w = raaktActief ? 0.62 + 0.16 * Math.sin(t * 2.4) : 0.15;
    pushSeg(x1, y1, x2, y2, w);
  }

  // 2. De drie verticale Zuilen als subtiele kosmische richtlijnen
  const zW = 0.08;
  pushSeg(-0.48 * scale * ademen, -0.50 * scale, -0.48 * scale * ademen, 0.72 * scale, zW);
  pushSeg( 0.48 * scale * ademen, -0.50 * scale,  0.48 * scale * ademen, 0.72 * scale, zW);
  pushSeg( 0.00, -0.96 * scale, 0.00, 0.96 * scale, 0.12);

  // 3. De Bliksemschicht van Creatie (subtiele lichtader langs de emanatie-volgorde)
  const maxStep = Math.floor(bliksemVoortgang * (BLIKSEM_VOLGORDE.length - 1));
  for (let i = 0; i < maxStep; i++) {
    const [x1, y1] = pos(BLIKSEM_VOLGORDE[i]);
    const [x2, y2] = pos(BLIKSEM_VOLGORDE[i + 1]);
    pushSeg(x1, y1, x2, y2, 0.25);
  }

  // 4. Alle 10 Sefirot + Da'at als sacrale lichtringen
  for (const s of SEFIROT) {
    const [cx, cy] = pos(s.id);
    const isActief = s.id === actieveId;
    const baseR = (isActief ? 0.105 : (s.id === 'daat' ? 0.056 : 0.062)) * (scale / 0.88);
    pushCir(cx, cy, baseR, isActief ? 1.05 : (s.id === 'daat' ? 0.24 : 0.40));
    if (isActief) {
      // Dubbele kroonring + ademende aura + 12 fijne lichtstralen rond de actieve Sefira
      pushCir(cx, cy, baseR * 0.62, 0.74);
      pushCir(cx, cy, baseR * (1.38 + 0.08 * Math.sin(t * 2.2)), 0.44);
      for (let k = 0; k < 12; k++) {
        const ang = (k / 12) * Math.PI * 2 + t * 0.18;
        const r1 = baseR * 1.05;
        const r2 = baseR * (k % 3 === 0 ? 1.85 : 1.45);
        pushSeg(
          cx + Math.cos(ang) * r1, cy + Math.sin(ang) * r1,
          cx + Math.cos(ang) * r2, cy + Math.sin(ang) * r2,
          0.38
        );
      }
    } else {
      pushCir(cx, cy, baseR * 0.24, 0.30);
    }
  }

  outBuf.segCount = sc;
  outBuf.cirCount = cc;
}
