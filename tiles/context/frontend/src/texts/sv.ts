import type { en } from "./en";

export const sv: typeof en = {
  // A page of the library, in the Pages tab, the search and the reader
  upToDate: "Aktuell",
  stale: "Inaktuell",
  source: "Källa",
  section: "Avsnitt",
  noSection: "Inget avsnitt",
  uploaded: "Uppladdad",
  fetched: "Hämtad",
  changed: "Ändrad",
  status: "Status",
  untitled: "Utan titel",
  open: "Öppna",
  openPage: (name: string) => `Öppna ${name}`,
  uploadedAt: (when: string) => `Uppladdad ${when}`,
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
};
