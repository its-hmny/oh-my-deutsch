import type { Topic } from '@/lib/drills/types';

/**
 * Vocabulary topics, following the lesson units' domains: the desktop's `content::TOPICS`
 * (content/src/lib.rs). Every noun has one. helpers/parity/content.json lists them too, and both
 * apps' tests check they agree.
 */
export const TOPICS: readonly Topic[] = [
  { id: 'people', label: 'People', description: 'family, friends, people' },
  { id: 'things', label: 'Things', description: 'everyday objects, colours' },
  { id: 'time', label: 'Time', description: 'days, months, seasons, the clock' },
  { id: 'leisure', label: 'Leisure', description: 'hobbies, free time, sport' },
  { id: 'food', label: 'Food', description: 'food, drink, cooking' },
  { id: 'home', label: 'Home', description: 'house, rooms, furniture' },
  { id: 'body', label: 'Body', description: 'clothes, the body, health' },
  { id: 'work', label: 'Work', description: 'jobs, the office, careers' },
  { id: 'travel', label: 'Travel', description: 'the city, transport, holidays' },
  { id: 'nature', label: 'Nature', description: 'weather, animals, the environment' },
  { id: 'feelings', label: 'Feelings', description: 'feelings, character, relationships' },
  { id: 'education', label: 'Education', description: 'school, studies, media, technology' },
  { id: 'society', label: 'Society', description: 'money, politics, culture, science' },
];
