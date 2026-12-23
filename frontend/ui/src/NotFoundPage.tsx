import { PageLayout, Panel } from "@skali/kit";
import { RouteArrowLink } from "./RouteArrowLink";

export function NotFoundPage() {
  return (
    <PageLayout title="Page not found">
      <div className="max-w-md">
        <Panel>
          <p>There is no page at this address.</p>
          <RouteArrowLink to="/">Back to the panel</RouteArrowLink>
        </Panel>
      </div>
    </PageLayout>
  );
}
