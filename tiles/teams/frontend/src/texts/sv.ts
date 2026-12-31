import type { en } from "./en";

export const sv: typeof en = {
  // Sidan Lag
  title: "Lag",
  lead: "Alla lag, med ledare och träningstider.",
  loadFailed: "Lagen kunde inte läsas in. Ladda om sidan för att försöka igen.",
  noTeams: "Det finns inga lag än.",
  otherTeams: "Övriga lag",
  noCoach: "Ingen ledare angiven",
  coaches: "Ledare",
  noPractices: "Inga träningstider angivna",
  to: "till",
  // Laginställningar
  settingsTitle: "Laginställningar",
  settingsLead: "Vilka lag som finns och var de hämtas ifrån.",
  svenskalag: "Svenskalag",
  settingsLoadFailed: "Inställningarna kunde inte läsas in. Ladda om sidan.",
  // Fliken Lag
  manageTeams: "Hantera lagen",
  emptyRoster:
    "Det finns inga lag än. Spara adressen till laglistan på fliken Svenskalag och tryck på Synka nu, eller lägg till ett lag för hand här.",
  rosterIntro:
    "Ta bort det som inte är ett lag, till exempel ett läger. Det du lägger till för hand är märkt. Resten kommer från Svenskalag och rättas där.",
  noneActive: "Inget lag är aktivt, så medlemmarna ser inga.",
  allRemoved: "Alla lag är borttagna, så medlemmarna ser inga.",
  addTeam: "Lägg till lag",
  delistedTeams: "Lag som saknas i laglistan",
  delistedHint:
    "De här finns inte längre i laglistan, så medlemmar och LLM:er ser dem inte. Ta bort ett lag eller behåll det som ett eget. Ett lag som kommer tillbaka till listan visas igen av sig självt.",
  removedTeams: "Borttagna lag",
  removedHint: "Medlemmar och LLM:er ser inte de här, och en synkning läser inte deras sidor.",
  keepAsManual: "Behåll som eget lag",
  remove: "Ta bort",
  edit: "Ändra",
  delete: "Radera",
  restore: "Återställ",
  teamAddedByHand: "Tillagt för hand",
  addedByHand: "Tillagd för hand",
  practices: "Träningar",
  addCoach: "Lägg till ledare",
  addPractice: "Lägg till träning",
  toTeam: (team: string) => `i ${team}`,
  coachOfTeam: (name: string, team: string) => `ledaren ${name} i ${team}`,
  dayAndTime: (day: string, time: string) => `${day} kl. ${time}`,
  practiceOfTeam: (when: string, team: string) => `träningen ${when} i ${team}`,
  teamDeleted: (team: string) => `${team} är raderat.`,
  teamRemoved: (team: string) => `${team} är borttaget. Det finns under Borttagna lag längre ner.`,
  teamKept: (team: string) =>
    `${team} behålls som ett lag tillagt för hand. Det finns bland de andra lagen nedanför.`,
  teamRestored: (team: string) => `${team} är återställt.`,
  teamSaved: (team: string) => `${team} är sparat.`,
  teamAdded: (team: string) => `${team} är tillagt.`,
  coachAdded: (name: string, team: string) => `${name} är tillagd i ${team}.`,
  practiceAdded: (team: string) => `Träningen är tillagd i ${team}.`,
  coachSaved: (name: string) => `${name} är sparad.`,
  practiceSaved: "Träningen är sparad.",
  coachDeleted: (name: string, team: string) => `${name} är raderad från ${team}.`,
  practiceDeleted: (team: string) => `Träningen för ${team} är raderad.`,
  // Ledarens användare
  coachWithoutUser: "Ledare utan användare",
  noUser: "Ingen användare",
  linkedTo: (user: string) => `Kopplad till ${user}`,
  linkUser: "Koppla användare",
  changeUser: "Byt användare",
  forCoach: (name: string, team: string) => `för ledaren ${name} i ${team}`,
  userOfCoach: (name: string) => `Användare för ${name}`,
  user: "Användare",
  chooseUserFirst: "Välj en användare i listan.",
  userOption: (name: string, status: string) => `${name} (${status})`,
  userRegistered: "Registrerad",
  userInvited: "Inbjuden",
  userActive: "Aktiv",
  userDisabled: "Inaktiverad",
  userDetail: (status: string, added: string) => `${status}, tillagd ${added}`,
  pickCoachHint:
    "Välj en användare i listan för att koppla den. Ett annat namn sparas som bara ett namn.",
  registerUser: "Registrera som ny användare",
  registerHint: (name: string) =>
    `Finns ${name} inte i listan? Registrera då en ny användare, utan e-postadress och inloggning.`,
  sameName: (users: string) =>
    `Det finns redan en användare med det namnet: ${users}. Om det är samma person, välj användaren i listan och tryck på Koppla användare. Registrera en ny användare bara för en annan person med samma namn.`,
  registerAnyway: "Registrera en ny ändå",
  userNameExists:
    "Nu finns det en användare med det namnet. Tryck på Koppla användare för ledaren igen, för att koppla den eller registrera en ny.",
  removeLink: "Ta bort kopplingen",
  readingUsers: "Läser in användarna…",
  usersLoadFailed: "Användarna kunde inte läsas in. Avbryt och försök igen.",
  userLinked: (name: string) => `${name} är kopplad till användaren.`,
  userRegisteredAndLinked: (name: string) => `${name} är registrerad som användare och kopplad.`,
  linkRemoved: (name: string) => `Kopplingen för ${name} är borttagen.`,
  userGone: "Användaren finns inte längre. Välj en annan.",
  coachHasUser: (team: string) => `Ledaren i ${team} har redan en användare.`,
  registerForbidden: "Bara en administratör kan registrera en användare.",
  // The Lead teams tab
  leadTeams: "Leda lag",
  leadHint: "Välj en användare och kryssa i lagen som den leder.",
  untickHint:
    "När du kryssar ur ett lag tas användarens koppling till det bort. En ledare som bara finns som den här användaren tas bort från laget; en med ett eget namn står kvar.",
  teamsOf: (name: string) => `Lag som ${name} leder`,
  saveTeams: "Spara lagen",
  noTeamsToLead: "Det finns inga lag att leda än. Lägg till ett på fliken Lag.",
  teamsOfSaved: (name: string) => `Lagen för ${name} är sparade.`,
  teamsOfUnsure: (name: string) =>
    `Det kanske inte fungerade för ${name}. Ladda om sidan och kontrollera kryssen.`,
  // Frågorna innan något tas bort eller behålls
  deleteCoach: "Radera ledare",
  deletePractice: "Radera träning",
  askDeleteCoach: (name: string, team: string) =>
    `Radera ${name} från ${team}? Det går inte att ångra.`,
  askDeletePractice: (when: string, team: string) =>
    `Radera träningen ${when} för ${team}? Det går inte att ångra.`,
  askKeep: (team: string) =>
    `Behålla ${team} som eget lag? Medlemmar och LLM:er ser det igen, med ledare och träningar, och ingen synkning ändrar det. Om det kommer tillbaka till laglistan läggs det till som ett lag för sig.`,
  deleteTeam: "Radera lag",
  removeTeam: "Ta bort lag",
  askDeleteTeam: (team: string) => `Radera ${team} för gott? Det går inte att ångra.`,
  askRemoveDelisted: (team: string) =>
    `Ta bort ${team}? Medlemmar och LLM:er ser det inte, inte heller om det kommer tillbaka till laglistan. Du kan återställa det under Borttagna lag.`,
  askRemove: (team: string) =>
    `Ta bort ${team}? Medlemmar och LLM:er ser det inte längre, och en synkning hoppar över det. Du kan återställa det under Borttagna lag.`,
  // Varför inget hände med ett lag
  teamGone: (team: string) => `${team} finns inte längre.`,
  teamNotRemoved: (team: string) => `${team} är inte borttaget, så det finns inget att återställa.`,
  teamNotDelisted: (team: string) =>
    `${team} saknas inte i laglistan, så det finns inget att besluta om det.`,
  teamCrawled: (team: string) =>
    `${team} kommer från Svenskalag. Ändra det där, så kommer ändringen hit vid nästa synkning.`,
  teamNeedsName: "Ett lag måste ha ett namn. Skriv ett och försök igen.",
  teamUnsure: (team: string) =>
    `Det kan ha misslyckats för ${team}. Kontrollera listan nedanför och försök sedan igen.`,
  // Formulären för ett lag, en ledare och en träning
  editTeam: (team: string) => `Ändra ${team}`,
  addCoachTo: (team: string) => `Lägg till ledare i ${team}`,
  addPracticeTo: (team: string) => `Lägg till träning i ${team}`,
  editCoachOf: (team: string) => `Ändra ledare i ${team}`,
  editPracticeOf: (team: string) => `Ändra träning i ${team}`,
  name: "Namn",
  group: "Grupp",
  groupHint: "Valfritt. Skriv en grupp så som den skrivs här för att lägga laget under den.",
  role: "Roll",
  roleHint: "Valfritt, till exempel Huvudtränare.",
  weekday: "Veckodag",
  chooseWeekday: "Välj en veckodag",
  starts: "Börjar",
  ends: "Slutar",
  hall: "Hall",
  optional: "Valfritt.",
  note: "Anteckning",
  noteHint: "Valfritt, till exempel varannan vecka.",
  seenByAll: "Alla som får använda tilen Lag ser det du skriver här, även via MCP.",
  saveChanges: "Spara ändringarna",
  cancel: "Avbryt",
  // Varför inget hände med en ledare eller träning
  coachNeedsName: "En ledare måste ha ett namn. Skriv ett och försök igen.",
  weekdayUnknown: "Välj en veckodag.",
  startInvalid: "Skriv när träningen börjar, i timmar och minuter.",
  endInvalid: "Skriv när träningen slutar, i timmar och minuter.",
  endNotAfterStart: "Sluttiden måste vara senare än starttiden.",
  entryCrawled:
    "Det här kommer från Svenskalag. Ändra det där, så kommer ändringen hit vid nästa synkning.",
  teamIsRemoved: (team: string) =>
    `${team} är borttaget, så inget lades till. Återställ laget på fliken Lag först.`,
  coachGone: (team: string) => `Den ledaren i ${team} finns inte längre.`,
  practiceGone: (team: string) => `Den träningen i ${team} finns inte längre.`,
  entryUnsure: (team: string) =>
    `Det kan ha misslyckats för ${team}. Kontrollera fliken Lag och försök sedan igen.`,
  // Fliken Svenskalag: källan
  teamList: "Laglista",
  address: "Adress till laglistan",
  addressHint:
    "Hela adressen till sidan som listar lagen, till exempel https://club.example/our-teams",
  headings: "Rubriker på ett lags sida",
  coachHeadings: "Rubriker för ledare",
  coachHeadingsHint: "En per rad. Namnen under någon av dem är ledare.",
  otherHeadings: "Andra rubriker",
  otherHeadingsHint: "En per rad. Någon av dem avslutar en lista med ledare.",
  pace: "Takt",
  pause: "Paus mellan anrop, i sekunder",
  saveSettings: "Spara inställningarna",
  saved: "Sparat.",
  notSaved: "Inte sparat.",
  saveAddress: "Spara adressen",
  askElsewhere: (teams: number) =>
    teams === 1
      ? "Adressen ligger på en annan webbplats. En synkning läser listan där. Finns det 1 lag från den nuvarande webbplatsen inte på den, saknas det sedan i laglistan: medlemmar och LLM:er ser det inte längre. Vill du spara adressen?"
      : `Adressen ligger på en annan webbplats. En synkning läser listan där. De av de ${teams} lagen från den nuvarande webbplatsen som inte finns på den saknas sedan i laglistan: medlemmar och LLM:er ser dem inte längre. Vill du spara adressen?`,
  addressInvalid:
    "Adressen till laglistan måste vara fullständig och börja med http:// eller https://.",
  coachHeadingsEmpty: "Skriv minst en rubrik för ledare.",
  headingInBoth:
    "En rubrik finns i båda listorna. Ha den bara i en av dem. Stora bokstäver och ett kolon på slutet gör den inte till en annan rubrik.",
  settingsSaveFailed: "Kunde inte spara inställningarna. Kontrollera värdena och försök igen.",
  // Fliken Svenskalag: synkningarna
  sync: "Synkning",
  syncNow: "Synka nu",
  syncingButton: "Synkar…",
  syncing: "Synkar",
  done: "Klar",
  doneWithErrors: "Klar med sidfel",
  failed: "Misslyckades",
  interrupted: "Avbruten",
  alreadyRunning: "En synkning pågår, så en till kan inte startas.",
  saveAddressFirst: "Spara först adressen till laglistan nedanför för att synka.",
  notStartedRunning: "Inte startad: en synkning pågår redan.",
  notStartedNoSource: "Inte startad: ingen adress till laglistan är sparad.",
  startUnsure: "Synkningen har kanske inte startat. Kontrollera nedanför och försök sedan igen.",
  syncsLoadFailed: "Synkningarna kunde inte läsas in. Ladda om sidan.",
  noSyncYet: "Ingen synkning än. Synka nu läser laglistan och sedan varje lags sida.",
  pagesRead: "Lästa lagsidor",
  pagesLeft: "Kvar att läsa",
  seconds: (seconds: number) => `${seconds} s`,
  minutes: (minutes: number, seconds: number) => `${minutes} min ${seconds} s`,
  runningFor: (time: string) => `Har pågått i ${time}.`,
  nowAt: (page: string) => `Nu på ${page}`,
  readingList: "Läser laglistan",
  storingTeams: "Sparar lagen",
  nothingChanged: "Ingenting ändrades.",
  cutOff: "Synkningen avbröts, till exempel av en omstart. Synka nu kör den igen.",
  // Vad en synkning ändrade och hittade
  added: "Tillagda",
  updated: "Uppdaterade",
  pagesFailedLabel: "Misslyckade sidor",
  delisted: "Saknas i laglistan",
  delistedResultHint:
    "De finns inte längre i laglistan, så medlemmar och LLM:er ser dem inte. Bestäm på fliken Lag vad som händer med vart och ett.",
  pagesFailed: (count: number) => `${count} ${count === 1 ? "sida" : "sidor"} misslyckades`,
  teamsAdded: (count: number) => `${count} lag ${count === 1 ? "tillagt" : "tillagda"}`,
  teamsUpdated: (count: number) => `${count} lag ${count === 1 ? "uppdaterat" : "uppdaterade"}`,
  teamsReturned: (count: number) => `${count} lag tillbaka i laglistan`,
  teamsWithoutCoaches: (count: number) => `${count} lag utan ledare`,
  hadCoaches: "Hade ledare, nu inga",
  hadPractices: "Hade träningar, nu inga",
  coachesLostHint:
    "Deras ledare har tagits bort. Kontrollera lagets sida: klubben kan ha börjat skriva det på ett nytt sätt.",
  practicesLostHint:
    "Deras träningar har tagits bort. Kontrollera lagets sida: klubben kan ha börjat skriva det på ett nytt sätt.",
  // The coaches that were not linked
  notLinked: "Ledare utan koppling till en användare",
  severalUsersHint:
    "Flera användare har samma namn som en ledare här, så ingen kopplades. Koppla var och en på fliken Lag.",
  noUserHint:
    "En synkning kopplar en ledare när en användare har samma namn. Lägg till användaren, så kopplar nästa synkning.",
  coachesNoUser: (count: number) => `${count} ledare vars namn ingen användare har`,
  // Raderna som inte lästes
  linesNotRead: "Rader som inte lästes",
  linesNotReadHint:
    "De här raderna på lagens sidor gav varken ledare eller träning. Du kan lägga till det de säger för hand.",
  fromLineTo: (line: string, team: string) => `från raden ${line} i ${team}`,
  goneNothingAdded: "Det här laget finns inte längre, så inget kan läggas till i det.",
  removedRestoreFirst:
    "Det här laget är borttaget. Återställ det på fliken Lag för att lägga till i det.",
  // Historiken över synkningarna
  history: "Tidigare synkningar",
  startedBySkali: "Startad av skali",
  startedBy: (name: string) => `Startad av ${name}`,
  ended: (time: string) => `Avslutad ${time}.`,
  notEnded: "Inte avslutad än.",
  noEnd: "Inget slut är registrerat.",
  addedCount: (count: number) => (count === 1 ? "1 tillagt" : `${count} tillagda`),
  updatedCount: (count: number) => (count === 1 ? "1 uppdaterat" : `${count} uppdaterade`),
  delistedCount: (count: number) => `${count} saknas i laglistan`,
  returnedCount: (count: number) => `${count} tillbaka i laglistan`,
};
