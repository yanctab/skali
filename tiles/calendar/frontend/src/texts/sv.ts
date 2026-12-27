import type { en } from "./en";

export const sv: typeof en = {
  nameLabel: "Namn i det här inlägget",
  nameHint: (full: string) =>
    `I stället för ${full}, bara i det här inlägget. Kalendern behåller hela namnet. Töm rutan för att använda det igen.`,
  nameTooWide: (name: string) => `${name} är för brett för bilden.`,
  nameTooLong: "Använd högst 60 tecken.",
  useName: "Använd namnet",
  tooWide: "För bred",
  postTextHint:
    "Ändra den som du vill och kopiera sedan. Ändringarna sparas inte, och texten skrivs om när du kryssar i eller ur en match eller ändrar ett namn.",
  pictureTooWideHome: (game: string) =>
    `Texten för ${game} är för bred för ytan. Skriv ett kortare namn på vårt lag under Namn i det här inlägget vid matchen, eller avmarkera matchen.`,
  pictureTooWideAway: (game: string) =>
    `Texten för ${game} är för bred för ytan. Skriv ett kortare namn på motståndaren under Namn i det här inlägget vid matchen, eller avmarkera matchen.`,
  calendarSettings: "Kalenderinställningar",
  calendarSettingsLead: "Välj var kalendern hämtar sina händelser.",
  postSettings: "Inställningar för helginlägget",
  postSettingsLead:
    "Ställ in hur helginlägget ser ut och skrivs, och vem det mejlas till varje vecka.",
  pictureTab: "Bild",
  textTab: "Text och hemmaplaner",
  mailTab: "Mottagare och veckoutskick",
  lookSaved: "Utseendet sparades.",
  lookAndSampleSaved: "Utseendet sparades och exempelbilden uppdaterades.",
  sampleNoBackground:
    "Det finns ingen bakgrundsbild än, så exempelbilden ritades inte. Ladda upp en ovanför.",
  sampleTooMany:
    "De påhittade matcherna får inte plats på ytan, så exempelbilden uppdaterades inte. Gör ytan större och spara utseendet igen.",
  sampleTooWide:
    "En påhittad match är för bred för ytan, så exempelbilden uppdaterades inte. Gör ytan bredare och spara utseendet igen.",
  sampleNotDrawn: "Exempelbilden kunde inte ritas. Ladda upp bakgrundsbilden igen.",
  noBackground:
    "Ingen bakgrundsbild har laddats upp än. En admin behöver ladda upp en under fliken Bild i Inställningar för helginlägget.",
  noHomeVenues:
    "Inga hemmaplaner är inställda än. En admin lägger till dem under fliken Text och hemmaplaner i Inställningar för helginlägget.",
  kindMatch: "Match",
  kindCup: "Cup",
  kindPractice: "Träning",
  kindEvent: "Övrigt",
  cancelled: "Inställd",
  team: "Lag",
  homeTeam: "Hemmalag",
  awayTeam: "Bortalag",
  series: "Serie",
  day: "Dag",
  starts: "Börjar",
  ends: "Slutar",
  time: "Tid",
  allDay: "Heldag",
  gathering: "Samling",
  venue: "Plats",
  description: "Beskrivning",
  source: "Källa",
  imported: "Importerad",
  addedInSkali: "Tillagd i skali",
  descriptionFailed: "Beskrivningen kunde inte hämtas. Stäng aktiviteten och öppna den igen.",
  edit: "Redigera",
  delete: "Radera",
};
