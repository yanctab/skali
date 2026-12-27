export const en = {
  nameLabel: "Name in this post",
  nameHint: (full: string) =>
    `In place of ${full}, in this post only. The calendar keeps the full name. Empty the box to use it again.`,
  nameTooWide: (name: string) => `${name} is too wide for the picture.`,
  nameTooLong: "Use at most 60 characters.",
  useName: "Use this name",
  tooWide: "Too wide",
  postTextHint:
    "Change it as you like, then copy it. Your changes are not saved, and ticking a game or changing a name writes the text anew.",
  pictureTooWideHome: (game: string) =>
    `The text of ${game} is too wide for the area. Write a shorter one for our team under Name in this post at the game, or untick the game.`,
  pictureTooWideAway: (game: string) =>
    `The text of ${game} is too wide for the area. Write a shorter one for the opponent under Name in this post at the game, or untick the game.`,
  calendarSettings: "Calendar settings",
  calendarSettingsLead: "Choose where the calendar gets its events.",
  postSettings: "Weekend post settings",
  postSettingsLead: "Set how the weekend post looks and reads, and who it is mailed to every week.",
  pictureTab: "Picture",
  textTab: "Text and venues",
  mailTab: "Recipients and weekly mail",
  lookSaved: "Look saved.",
  lookAndSampleSaved: "Look saved and sample updated.",
  sampleNoBackground:
    "No background yet, so the sample was not drawn. Upload one above.",
  sampleTooMany:
    "The made-up games do not fit the area, so the sample was not updated. Make the area bigger and save the look again.",
  sampleTooWide:
    "A made-up game is too wide for the area, so the sample was not updated. Make the area wider and save the look again.",
  sampleNotDrawn: "The sample could not be drawn. Upload the background again.",
  noBackground:
    "No background uploaded yet. An admin needs to upload one on the Picture tab of Weekend post settings.",
  noHomeVenues:
    "No home venues are set yet. An admin adds them on the Text and venues tab of Weekend post settings.",
};
