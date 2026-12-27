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
};
