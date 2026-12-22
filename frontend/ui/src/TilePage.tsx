import type { TilePageProps } from "@skali/kit";
import type { ComponentType } from "react";
import { useParams } from "react-router";
import { client } from "./client";

type Props = Pick<TilePageProps, "moduleId" | "tileId"> & { Page: ComponentType<TilePageProps> };

/** One tile page, given what the contract promises it. */
export function TilePage({ Page, moduleId, tileId }: Props) {
  const params = useParams();
  return <Page client={client} moduleId={moduleId} tileId={tileId} params={params} />;
}
