import type { TilePageProps } from "@skali/kit";
import { useState, type ComponentType } from "react";
import { useLocation, useParams } from "react-router";
import { pageClient } from "./client";
import { NotPermittedPage } from "./NotPermittedPage";

type Props = Pick<TilePageProps, "moduleId" | "tileId"> & { Page: ComponentType<TilePageProps> };

/** One tile page, given what the contract promises it. */
export function TilePage(props: Props) {
  // One instance per address: a refusal does not follow to another one
  const { pathname } = useLocation();
  return <PageAt key={pathname} {...props} />;
}

function PageAt({ Page, moduleId, tileId }: Props) {
  const params = useParams();
  const [refused, setRefused] = useState(false);
  const [client] = useState(() => pageClient(() => setRefused(true)));
  if (refused) {
    return <NotPermittedPage />;
  }
  return <Page client={client} moduleId={moduleId} tileId={tileId} params={params} />;
}
