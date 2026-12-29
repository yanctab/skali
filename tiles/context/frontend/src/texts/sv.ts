import type { en } from "./en";

export const sv: typeof en = {
  // A page of the library, in the Pages tab, the search and the reader
  upToDate: "Aktuell",
  stale: "Inaktuell",
  source: "Källa",
  section: "Avsnitt",
  noSection: "Inget avsnitt",
  documentUploaded: "Uppladdat",
  fetched: "Hämtad",
  changed: "Ändrad",
  documentChanged: "Ändrat",
  status: "Status",
  untitled: "Utan titel",
  open: "Öppna",
  openPage: (name: string) => `Öppna ${name}`,
  documentUploadedAt: (when: string) => `Uppladdat ${when}`,
  fetchedAt: (when: string) => `Hämtad ${when}`,
  // The reader
  asMarkdown: "Texten så som en LLM får den, i Markdown.",
  noPage: "Sidan finns inte längre i biblioteket.",
  pageLoadFailed: "Sidan kunde inte läsas in. Gå tillbaka och öppna den igen.",
  // The Pages tab
  allPages: "Alla sidor",
  noPages: "Det finns inga sidor ännu. Hämta webbplatsen på fliken Svenskalag.",
  pagesLoadFailed: "Sidorna kunde inte läsas in. Ladda om sidan.",
  // The search page
  searchTitle: "Bibliotekssök",
  searchLead: "Hitta det biblioteket har om några ord.",
  searchLabel: "Sök i biblioteket",
  searchHint: "Alla ord måste finnas med. ”En fras”, or och -ord fungerar också.",
  search: "Sök",
  searching: "Söker…",
  searchFailed: "Sökningen gick inte igenom. Försök igen.",
  nothingMatches: (query: string) => `Inget matchar ”${query}”. Prova färre eller andra ord.`,
  bestResults: (most: number) =>
    `De ${most} bästa träffarna. Lägg till ett ord för att begränsa sökningen.`,
  results: (count: number) => (count === 1 ? "1 träff." : `${count} träffar.`),
  under: (headings: string) => `Under ${headings}`,
  backToResults: "Tillbaka till träffarna",
  backToSearch: "Tillbaka till sökningen",
  // The Context settings page
  settingsTitle: "Biblioteksinställningar",
  settingsLead: "Det biblioteket innehåller, för människor och deras LLM:er att läsa.",
  settingsTabs: "Källa, sidor och dokument",
  svenskalagTab: "Svenskalag",
  pagesTab: "Sidor",
  documentsTab: "Dokument",
  sourceLoadFailed: "Källan kunde inte läsas in. Ladda om sidan.",
  setUpFailed: "Det gick inte att börja lägga upp källan. Försök igen.",
  website: "Webbplats",
  noWebsite:
    "Ingen webbplats är inlagd. När du lägger upp den utgår du från de vanliga avsnitten och undantagen för en Svenskalag-sida; du lägger till adressen.",
  setUp: "Lägg upp",
  sourceDeleted: "Källan och dess sidor är raderade.",
  // The source's form
  startAddress: "Startadress",
  otherAddresses: "Andra adresser",
  otherAddressesHint: "På samma webbplats, en per rad.",
  sections: "Avsnitt",
  sectionsHint:
    "Bara sidor som matchar ett avsnitt hämtas. Lägg till sökvägarna till era egna lag. Ett * står för valfri text.",
  sectionNumber: (number: number) => `Avsnitt ${number}`,
  sectionName: "Namn",
  sectionInterval: "Hämtas",
  everyDay: "Varje dag",
  everyWeek: "Varje vecka",
  every30Days: "Var 30:e dag",
  once: "En gång",
  description: "Beskrivning",
  paths: "Sökvägar",
  pathsHint: "En per rad, och varje börjar med /.",
  removeSection: "Ta bort avsnittet",
  addSection: "Lägg till avsnitt",
  excludes: "Undantag",
  excludedPaths: "Sökvägar som aldrig hämtas",
  excludedPathsHint: "En per rad. De vanliga utelämnar sidorna om spelare.",
  pace: "Takt",
  pause: "Paus mellan anrop, i sekunder",
  maxPages: "Flest sidor i en hämtning",
  userAgent: "User-Agent",
  userAgentHint:
    "Så presenterar sig hämtaren. Lämna tomt för det vanliga; du kan lägga till en kontaktadress.",
  advanced: "Avancerat",
  contentIds: "Id för innehållselement",
  contentIdsHint:
    "Ett per rad, prövas i ordning: det första som en sida har innehåller dess text. En sida utan något av dem läses hel, utan sina menyer.",
  cutAt: "Klipp vid",
  cutAtHint: "En per rad. Texten från en sådan rad och framåt utelämnas.",
  removeLines: "Ta bort",
  removeLinesHint: "En per rad. En sådan rad utelämnas.",
  saveSource: "Spara källan",
  saved: "Sparat.",
  startUrlInvalid: "Startadressen måste börja med http:// eller https://.",
  otherUrlInvalid: "Alla andra adresser måste börja med http:// eller https://.",
  patternInvalid: "Alla sökvägar, i ett avsnitt eller ett undantag, måste börja med /.",
  intervalUnknown: "Ett avsnitt har ett intervall som inte är känt. Välj ett i dess lista.",
  sectionNameEmpty: "Varje avsnitt behöver ett namn.",
  sectionNameTwice: "Två avsnitt har samma namn. Ge varje avsnitt ett eget.",
  sectionNameOfDocuments:
    "Dokument använder redan ett av de här avsnittsnamnen. Byt namn på avsnittet här, eller ge dokumenten ett annat avsnitt på fliken Dokument.",
  sourceSaveFailed: "Det gick inte att spara källan. Kontrollera värdena och försök igen.",
  // The crawl and its runs
  crawlHeading: "Hämtning",
  crawlNow: "Hämta nu",
  crawlingNow: "Hämtar…",
  everything: "Allt, även de sidor som inte står på tur ännu",
  runsLoadFailed: "Hämtningarna kunde inte läsas in. Ladda om sidan.",
  noRunYet: "Ingen hämtning ännu. Hämta nu hämtar in webbplatsen i biblioteket.",
  crawlAlreadyRunning: "Startades inte: en hämtning pågår redan.",
  crawlNoSource: "Startades inte: ingen webbplats är inlagd. Ladda om sidan.",
  crawlUnsure: "Hämtningen kanske inte startade. Kontrollera nedan och försök sedan igen.",
  statusRunning: "Hämtar",
  statusDone: "Klar",
  statusDoneWithErrors: "Klar med sidfel",
  statusFailed: "Misslyckades",
  statusInterrupted: "Avbruten",
  seconds: (seconds: number) => `${seconds} s`,
  minutes: (minutes: number, seconds: number) => `${minutes} min ${seconds} s`,
  runningFor: (time: string) => `Har pågått i ${time}.`,
  pagesFetched: "Hämtade sidor",
  queueLeft: "Kvar i kön",
  nowAt: (page: string) => `Är vid ${page}`,
  readingRobots: "Läser webbplatsens robots.txt",
  newPages: "Nya",
  changedPages: "Ändrade",
  unchangedPages: "Oförändrade",
  removedPages: "Borttagna",
  counts: (added: number, changed: number, unchanged: number, removed: number) =>
    [
      added === 1 ? "1 ny" : `${added} nya`,
      changed === 1 ? "1 ändrad" : `${changed} ändrade`,
      unchanged === 1 ? "1 oförändrad" : `${unchanged} oförändrade`,
      removed === 1 ? "1 borttagen" : `${removed} borttagna`,
    ].join(", ") + ".",
  errorCount: (count: number) => `${count} fel`,
  andMore: (count: number) => `och ${count} till`,
  nothingChanged: "Ingenting ändrades.",
  cutOff:
    "Hämtningen avbröts, till exempel av en omstart. Sidorna som den hämtade finns kvar, och nästa hämtning fortsätter.",
  runHistory: "Hämtningshistorik",
  startedBySkali: "Startad av skali",
  startedBy: (name: string) => `Startad av ${name}`,
  endedAt: (when: string) => `Slutade ${when}.`,
  notEnded: "Inte slut ännu.",
  noEnd: "Inget slut registrerat.",
  // Deleting the source
  deleteSource: "Radera källan",
  deleteForbidden: "Du får inte längre radera källan.",
  deleteWhileCrawling: "En hämtning pågår, så ingenting raderas. Försök igen när den är klar.",
  deleteUnanswered:
    "Inget svar kom tillbaka, och källan kan vara raderad eller inte. Ladda om sidan för att se.",
  countFailed: "Det gick inte att räkna sidorna. Försök igen.",
  deleteQuestion: (pages: number) =>
    `${
      pages === 0
        ? "Radera Svenskalag-källan? Biblioteket har inga sidor från den."
        : `Radera Svenskalag-källan och dess ${pages} ${pages === 1 ? "sida" : "sidor"}?`
    } Även källans avsnitt, undantag och övriga inställningar raderas. Hämtningshistoriken sparas. Det går inte att ångra.`,
  // The Documents tab
  documentsLoadFailed: "Dokumenten kunde inte läsas in. Ladda om sidan.",
  newDocument: "Nytt dokument",
  addDocument: "Lägg till ett dokument",
  addDocumentHint:
    "Word (.docx), ODT, PDF, Markdown (.md) eller text (.txt), högst 20 MB. Bilder tas inte med, och du ser texten innan den läggs till.",
  noDocuments: "Det finns inga dokument ännu. Välj en fil för att lägga till det första.",
  readingFile: "Läser filen…",
  fileReadFailed: "Filen kunde inte läsas. Försök igen.",
  documentOpenFailed: "Dokumentet kunde inte öppnas. Försök igen.",
  newEdition: "Ny utgåva",
  replaceFile: "Ersätt med en ny fil",
  replaceFileHint:
    "För en ny utgåva av dokumentet. Du ser dess text innan något ändras. Det du har skrivit nedan och inte sparat försvinner.",
  editHeading: (fileName: string) => `Redigera ${fileName}`,
  previewHeading: (fileName: string) => `Förhandsgranskning av ${fileName}`,
  addToLibrary: "Lägg till i biblioteket",
  saveChanges: "Spara ändringarna",
  replaceDocument: "Ersätt dokumentet",
  addFailed: "Dokumentet kunde inte läggas till. Försök igen.",
  saveFailed: "Dokumentet kunde inte sparas. Försök igen.",
  replaceFailed: "Dokumentet kunde inte ersättas. Försök igen.",
  documentAdded: (title: string) => `”${title}” har lagts till i biblioteket.`,
  documentSaved: (title: string) => `”${title}” har sparats.`,
  documentReplaced: (title: string) => `”${title}” har ersatts.`,
  documentDeleted: (title: string) => `”${title}” har raderats.`,
  // A document's form
  replacesNotice: (title: string) =>
    `När du sparar byts texten i ”${title}” ut mot den här. Ändringar som har gjorts för hand i den gamla texten går förlorade.`,
  pdfNotice:
    "En PDF ger oformaterad text: rubriker och tabeller går för det mesta förlorade. Kontrollera titeln, som kan vara bara filens namn, och se i texten efter ord som har tappat sitt bindestreck vid ett radslut och efter sidhuvuden eller sidfötter som finns kvar.",
  title: "Titel",
  sectionHint: "Välj ett som redan används, eller skriv ett nytt.",
  sourceAddress: "Källans adress",
  sourceAddressHint:
    "Där dokumentet också är publicerat, om det är det. Adressen börjar med http:// eller https://.",
  text: "Text",
  textHint: "I Markdown, så som en LLM får den. Rätta det som blev fel.",
  readByEveryone:
    "Alla som får läsa biblioteket kan läsa det här dokumentet, och det kan deras LLM också.",
  cancel: "Avbryt",
  // Why a file or a document is refused
  fileTypeUnknown:
    "Bara .docx-, .odt-, .pdf-, .md- och .txt-filer kan användas. Spara en äldre .doc-fil som .docx.",
  fileTooLarge: "Filen är större än 20 MB. Välj en mindre, eller dela upp den.",
  fileNotUtf8: "Filen är inte text i UTF-8. Spara den som UTF-8 och välj den igen.",
  fileUnreadable:
    "Filen kunde inte läsas. Kontrollera att den går att öppna utan lösenord och att namnet slutar så som filtypen ska.",
  fileScanned:
    "PDF-filen har ingen text, bara bilder, så som inskannade sidor. Välj en fil med text, till exempel den som sidorna skrevs ut från.",
  textTooLarge: "Texten är större än 1 MB. Dela upp den i flera dokument.",
  converterMissing:
    "Den här servern kan inte omvandla den här filtypen. Använd en .md- eller .txt-fil, eller be den som driver skali att installera pandoc (Word och ODT) eller poppler (PDF).",
  converterBusy: "En annan fil läses just nu. Välj filen igen om en stund.",
  conversionTooSlow: "Filen tog för lång tid att läsa. Dela upp den i flera dokument.",
  conversionOutOfMemory:
    "Filen behöver mer minne än servern ger. Ta bort stora bilder, eller dela upp den.",
  titleMissing: "Ge dokumentet en titel.",
  sectionMissing: "Ge dokumentet ett avsnitt.",
  urlInvalid: "Källans adress måste börja med http:// eller https://, eller lämnas tom.",
  sectionNameTaken:
    "Svenskalag-källan har ett avsnitt med det namnet. Ge dokumentet ett annat avsnitt.",
  noDocument: "Dokumentet finns inte längre i biblioteket.",
  // A file whose name a document's file has
  sameName: (fileName: string) => `Biblioteket har redan en fil med namnet ${fileName}`,
  sameNameHint:
    "Om det här är en ny utgåva, ersätt den gamla, så att en LLM inte hittar båda. Du ser texten innan något ändras.",
  replace: "Ersätt",
  replaceNamed: (title: string, section: string) => `Ersätt ${title} i ${section}`,
  inSection: (section: string) => `I ${section}`,
  addAsNew: "Lägg till som ett nytt dokument",
  // Deleting a document
  deleteDocument: "Radera dokumentet",
  deleteDocumentForbidden: "Du får inte längre radera dokument.",
  deleteDocumentUnanswered:
    "Inget svar kom tillbaka, och dokumentet kan vara raderat eller inte. Ladda om sidan för att se.",
  deleteDocumentQuestion: (title: string) =>
    `Radera ”${title}”? Det tas bort ur biblioteket, så att varken sökningen eller en LLM hittar det längre. Det går inte att ångra.`,
};
