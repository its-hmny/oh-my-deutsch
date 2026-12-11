import { LayoutDashboard } from 'lucide-react-native';

import { EmptyState } from '@/components/empty-state';
import { Page } from '@/components/page';

export default function DrillsScreen() {
  return (
    <Page title="Drills" description="Quick, focused practice on tricky vocabulary.">
      <EmptyState
        icon={LayoutDashboard}
        title="No drills yet."
        description="Articles, prefix verbs, irregular verbs and vocabulary come next."
      />
    </Page>
  );
}
