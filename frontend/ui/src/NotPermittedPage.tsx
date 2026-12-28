import { PageLayout, Panel } from "@skali/kit";
import { RouteArrowLink } from "./RouteArrowLink";
import { loginTexts } from "./texts/login";

export function NotPermittedPage() {
  return (
    <PageLayout title={loginTexts.notPermittedTitle}>
      <div className="max-w-md">
        <Panel>
          <p>{loginTexts.notPermitted}</p>
          <RouteArrowLink to="/">{loginTexts.backToPanel}</RouteArrowLink>
        </Panel>
      </div>
    </PageLayout>
  );
}
