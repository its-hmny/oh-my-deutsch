import { ChartPie } from 'lucide-react-native';

import { EmptyState } from '@/components/empty-state';
import { Page } from '@/components/page';

export default function ProgressScreen() {
  return (
    <Page title="Progress" description="How your German is coming along.">
      <EmptyState
        icon={ChartPie}
        title="No answers yet."
        description="Practise a drill or a lesson to see your progress here."
      />
    </Page>
  );
}
