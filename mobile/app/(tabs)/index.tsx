import { BookOpen } from 'lucide-react-native';

import { EmptyState } from '@/components/empty-state';
import { Page } from '@/components/page';

export default function LessonsScreen() {
  return (
    <Page title="Lessons" description="Work through the syllabus one lesson at a time.">
      <EmptyState
        icon={BookOpen}
        title="No lessons yet."
        description="The syllabus comes to your phone soon, starting with Erste Schritte."
      />
    </Page>
  );
}
