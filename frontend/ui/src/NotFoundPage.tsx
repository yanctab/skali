import { PageLayout } from "@skali/kit";
import { Link } from "react-router";

export function NotFoundPage() {
  return (
    <PageLayout title="Page not found">
      <Link to="/">Back to the panel</Link>
    </PageLayout>
  );
}
