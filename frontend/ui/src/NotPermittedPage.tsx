import { PageLayout } from "@skali/kit";
import { Link } from "react-router";

export function NotPermittedPage() {
  return (
    <PageLayout title="Not permitted">
      <p>You do not have access to this page.</p>
      <Link to="/">Back to the panel</Link>
    </PageLayout>
  );
}
