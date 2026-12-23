import { buttonClass, PageLayout } from "@skali/kit";
import { Link } from "react-router";

export function TileAccessPage() {
  return (
    <PageLayout
      title="Tile access"
      actions={
        <Link to="/admin/groups" className={`${buttonClass("outline")} no-underline`}>
          Back to Groups
        </Link>
      }
    >
      {null}
    </PageLayout>
  );
}
