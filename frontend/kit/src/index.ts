// The shared UI kit. Its classes are Tailwind's, its colours the theme's:
// the app that uses it names them and tells Tailwind to read this folder.
// What to use when is in the catalogue, `frontend/kit/README.md`.

export { ArrowLink } from "./ArrowLink";
export { Badge } from "./Badge";
export { Button, buttonClass } from "./Button";
export type { ButtonSize, ButtonVariant } from "./Button";
export { Card, cardTargetClass } from "./Card";
export { Checkbox, Switch } from "./Checkbox";
export { ConfirmDialog } from "./ConfirmDialog";
export { CopyField } from "./CopyField";
export { Eyebrow } from "./Eyebrow";
export { Figures } from "./Figures";
export { FormField } from "./FormField";
export { Hero } from "./Hero";
export { Hint } from "./Hint";
export * from "./icons";
export { IconChip } from "./IconChip";
export { KeyLines } from "./KeyLines";
export { capitalised, compareNames, dateFormat, formatNumber, isoDay } from "./format";
export { oneLanguageTexts, texts } from "./language";
export { Menu } from "./Menu";
export type { MenuGroup, MenuItem } from "./Menu";
export { Message } from "./Message";
export { MonthGrid } from "./MonthGrid";
export { MultiSelect } from "./MultiSelect";
export { Note } from "./Note";
export { PageLayout } from "./PageLayout";
export { Panel, panelTargetClass } from "./Panel";
export { PanelSurface } from "./PanelSurface";
export { PictureFrame } from "./PictureFrame";
export { PlainText } from "./PlainText";
export { Popover } from "./Popover";
export { Preview } from "./Preview";
export { LeadNote, Row, RowList } from "./RowList";
export { SectionTitle } from "./SectionTitle";
export { Select } from "./Select";
export { Summary } from "./Summary";
export { Tabs } from "./Tabs";
export { TextArea } from "./TextArea";
export { TextInput } from "./TextInput";
export { TileGrid } from "./TileGrid";
export { TimeGrid } from "./TimeGrid";
export { brandClass, TopBar } from "./TopBar";
export { trackTouch } from "./trackTouch";
export type { TilePageProps, TilePages } from "./pages";
export { addDays, inWords, lastDay, monday, monthDays } from "./calendar";
export type { GridEvent } from "./calendar";
