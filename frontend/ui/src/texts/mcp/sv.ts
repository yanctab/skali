import type { en } from "./en";

export const sv: typeof en = {
  title: "MCP",
  lead: "Hur en LLM når den här panelen och vad den får veta.",
  loadFailed: "Kunde inte läsa in MCP-inställningarna. Ladda om sidan.",
  connection: "Anslutning",
  turnOn: "Slå på MCP",
  anonymous: "Tillåt anslutning utan inloggning",
  anonymousHint:
    "Det här är enda sättet att ansluta tills det går att logga in via MCP. Alla som har adressen kan då använda det som är öppet för alla.",
  limit: "Anrop per minut och adress",
  limitHint: "Från 10 till 600. En adress som gör fler anrop nekas tills minuten har gått.",
  badLimit: "Välj ett heltal från 10 till 600.",
  saveLimit: "Spara gränsen",
  address: "Adress",
  addressNote: "Klistra in den i din LLM-klient där den frågar efter en MCP-server.",
  told: "Det en klient får veta",
  serverName: "Serverns namn",
  serverNameHint: "Lämnas fältet tomt används panelens namn.",
  instructions: "Instruktioner",
  instructionsHint:
    "Hur en LLM ska använda det den hittar här. Lämnas fältet tomt används texten som skali börjar med.",
  save: "Spara",
  saved: "Sparat.",
  saveFailed: "Kunde inte spara MCP-inställningarna. Försök igen.",
};
