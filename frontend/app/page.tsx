import { ForecastBoard } from "@/components/market/ForecastBoard";
import { GlobalStats } from "@/components/market/GlobalStats";
import { MarketOverview } from "@/components/market/MarketOverview";

export default function DashboardPage() {
  return (
    <div className="mx-auto max-w-[1500px] space-y-4 p-4 sm:p-6">
      <h1 className="sr-only">Dashboard</h1>
      <GlobalStats />
      <ForecastBoard />
      <MarketOverview />
    </div>
  );
}
