import { PageLayout, Panel } from "@skali/kit";
import { RouteArrowLink } from "./RouteArrowLink";

export function NotPermittedPage() {
  return (
    <PageLayout title="Not permitted">
      <div className="max-w-md">
        <Panel>
          <p>You do not have access to this page.</p>
          <RouteArrowLink to="/">Back to the panel</RouteArrowLink>
        </Panel>
      </div>
    </PageLayout>
  );
}
