import { PageLayout, Panel } from "@skali/kit";
import { RouteArrowLink } from "./RouteArrowLink";
import { loginTexts } from "./texts/login";

export function NotFoundPage() {
  return (
    <PageLayout title={loginTexts.notFoundTitle}>
      <div className="max-w-md">
        <Panel>
          <p>{loginTexts.notFound}</p>
          <RouteArrowLink to="/">{loginTexts.backToPanel}</RouteArrowLink>
        </Panel>
      </div>
    </PageLayout>
  );
}
